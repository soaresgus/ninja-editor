use crate::ollama::{MODEL, client};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EditSettings {
    pub resolution: String,
    pub fps: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EditAction {
    Cut {
        start_time: f64,
        end_time: f64,
    },
    Concat {
        videos: Vec<String>,
    },
    TextOverlay {
        content: String,
        start_time: f64,
        duration: f64,
        #[serde(default = "default_position")]
        position: String,
        #[serde(default = "default_font_size")]
        font_size: u32,
        #[serde(default = "default_color")]
        color: String,
    },
}

fn default_position() -> String {
    "bottom_center".into()
}
fn default_font_size() -> u32 {
    24
}
fn default_color() -> String {
    "#FFFFFF".into()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EditPlan {
    pub version: String,
    pub source_video: String,
    pub output_name: String,
    pub settings: EditSettings,
    pub actions: Vec<EditAction>,
}

const SYSTEM_PROMPT: &str = r##"
Você gera contratos JSON de edição de vídeo.
Responda SOMENTE com um objeto JSON (sem markdown, sem texto extra).

Cada item de "actions" DEVE ser um OBJETO com a chave "type". Nunca use strings soltas como "cut".

Exemplos válidos de actions:
- {"type":"cut","start_time":120,"end_time":150}
- {"type":"concat","videos":["a.mp4","b.mp4"]}
- {"type":"text_overlay","content":"Olá","start_time":0,"duration":3,"position":"bottom_center","font_size":24,"color":"#FFFFFF"}

Regras:
- Tempos SEMPRE em segundos numéricos (2:00 = 120, 2:30 = 150).
- Ações permitidas: cut, concat, text_overlay.
- Use o source_video informado pelo usuário.
- output_name padrão: "video_editado.mp4".
- settings padrão: {"resolution":"1080p","fps":30}.
"##;

fn response_schema() -> Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA
        .get_or_init(|| {
            json!({
                "type": "object",
                "required": ["version", "source_video", "output_name", "settings", "actions"],
                "properties": {
                    "version": { "type": "string" },
                    "source_video": { "type": "string" },
                    "output_name": { "type": "string" },
                    "settings": {
                        "type": "object",
                        "required": ["resolution", "fps"],
                        "properties": {
                            "resolution": { "type": "string" },
                            "fps": { "type": "number" }
                        }
                    },
                    "actions": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "required": ["type"],
                            "properties": {
                                "type": {
                                    "type": "string",
                                    "enum": ["cut", "concat", "text_overlay"]
                                },
                                "start_time": { "type": "number" },
                                "end_time": { "type": "number" },
                                "duration": { "type": "number" },
                                "content": { "type": "string" },
                                "videos": {
                                    "type": "array",
                                    "items": { "type": "string" }
                                },
                                "position": { "type": "string" },
                                "font_size": { "type": "number" },
                                "color": { "type": "string" }
                            }
                        }
                    }
                }
            })
        })
        .clone()
}

pub async fn plan_edit(prompt: String, source_video: String) -> Result<EditPlan, String> {
    let user = format!(
        "source_video: {source_video}\n\
         pedido: {prompt}\n\n\
         Exemplo de resposta para \"corte de 2:00 até 2:30\":\n\
         {{\"version\":\"1.0\",\"source_video\":\"{source_video}\",\"output_name\":\"video_editado.mp4\",\
         \"settings\":{{\"resolution\":\"1080p\",\"fps\":30}},\
         \"actions\":[{{\"type\":\"cut\",\"start_time\":120,\"end_time\":150}}]}}"
    );

    let content = client::chat_json_schema(MODEL, SYSTEM_PROMPT, &user, response_schema()).await?;
    let cleaned = strip_code_fence(&content);

    match parse_plan_flexible(cleaned, &prompt, &source_video) {
        Ok(plan) => Ok(plan),
        Err(first_err) => {
            // Modelo 0.5b costuma falhar: repara com heurística a partir do prompt humano.
            if let Ok(mut fallback) = heuristic_plan(&prompt, &source_video) {
                validate_plan(&mut fallback, &source_video)?;
                eprintln!(
                    "[ollama] JSON do modelo inválido ({first_err}); usando fallback heurístico"
                );
                return Ok(fallback);
            }
            Err(format!(
                "JSON inválido do modelo: {first_err}\nConteúdo recebido:\n{cleaned}"
            ))
        }
    }
}

fn parse_plan_flexible(
    raw: &str,
    prompt: &str,
    source_video: &str,
) -> Result<EditPlan, String> {
    let value: Value =
        serde_json::from_str(raw).map_err(|e| format!("JSON malformado: {e}"))?;

    let mut actions = parse_actions_value(&value["actions"], prompt)?;
    if actions.is_empty() {
        actions = heuristic_actions(prompt)?;
    }

    let settings = EditSettings {
        resolution: value["settings"]["resolution"]
            .as_str()
            .unwrap_or("1080p")
            .to_string(),
        fps: value["settings"]["fps"].as_u64().unwrap_or(30) as u32,
    };

    let mut plan = EditPlan {
        version: value["version"]
            .as_str()
            .unwrap_or("1.0")
            .to_string(),
        source_video: value["source_video"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(source_video)
            .to_string(),
        output_name: value["output_name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("video_editado.mp4")
            .to_string(),
        settings,
        actions,
    };

    validate_plan(&mut plan, source_video)?;
    Ok(plan)
}

fn parse_actions_value(actions: &Value, prompt: &str) -> Result<Vec<EditAction>, String> {
    let Some(items) = actions.as_array() else {
        return Ok(vec![]);
    };

    let mut out = Vec::new();
    for item in items {
        if let Some(kind) = item.as_str() {
            // Modelo devolveu "cut" / "concat" / "text_overlay" como string.
            out.extend(repair_bare_action(kind, prompt)?);
            continue;
        }

        if let Ok(action) = serde_json::from_value::<EditAction>(item.clone()) {
            out.push(action);
            continue;
        }

        // Objeto parcial sem tag interna correta.
        if let Some(action) = coerce_action_object(item, prompt)? {
            out.push(action);
        }
    }
    Ok(out)
}

fn repair_bare_action(kind: &str, prompt: &str) -> Result<Vec<EditAction>, String> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "cut" | "corte" | "trim" => {
            if let Some(action) = heuristic_cut(prompt) {
                Ok(vec![action])
            } else {
                Err(
                    "modelo retornou action \"cut\" sem tempos; não achei horários no prompt"
                        .into(),
                )
            }
        }
        "concat" | "juntar" | "merge" => Ok(heuristic_concat(prompt).into_iter().collect()),
        "text_overlay" | "text" | "texto" | "legenda" => {
            Ok(heuristic_text(prompt).into_iter().collect())
        }
        other => Err(format!("action string desconhecida: {other}")),
    }
}

fn coerce_action_object(item: &Value, prompt: &str) -> Result<Option<EditAction>, String> {
    let type_name = item
        .get("type")
        .and_then(|v| v.as_str())
        .or_else(|| item.get("action").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_ascii_lowercase();

    match type_name.as_str() {
        "cut" | "corte" => {
            let start = parse_time_value(&item["start_time"])
                .or_else(|| parse_time_value(&item["start"]))
                .or_else(|| heuristic_cut(prompt).and_then(|a| match a {
                    EditAction::Cut { start_time, .. } => Some(start_time),
                    _ => None,
                }));
            let end = parse_time_value(&item["end_time"])
                .or_else(|| parse_time_value(&item["end"]))
                .or_else(|| heuristic_cut(prompt).and_then(|a| match a {
                    EditAction::Cut { end_time, .. } => Some(end_time),
                    _ => None,
                }));
            match (start, end) {
                (Some(start_time), Some(end_time)) => {
                    Ok(Some(EditAction::Cut {
                        start_time,
                        end_time,
                    }))
                }
                _ => Ok(heuristic_cut(prompt)),
            }
        }
        "concat" | "juntar" => {
            let videos = item["videos"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect::<Vec<_>>()
                })
                .filter(|v| v.len() >= 2);
            if let Some(videos) = videos {
                Ok(Some(EditAction::Concat { videos }))
            } else {
                Ok(heuristic_concat(prompt))
            }
        }
        "text_overlay" | "text" | "texto" | "legenda" => {
            let content = item["content"]
                .as_str()
                .or_else(|| item["text"].as_str())
                .unwrap_or("")
                .to_string();
            if content.trim().is_empty() {
                return Ok(heuristic_text(prompt));
            }
            Ok(Some(EditAction::TextOverlay {
                content,
                start_time: parse_time_value(&item["start_time"]).unwrap_or(0.0),
                duration: parse_time_value(&item["duration"]).unwrap_or(3.0),
                position: item["position"]
                    .as_str()
                    .unwrap_or("bottom_center")
                    .to_string(),
                font_size: item["font_size"].as_u64().unwrap_or(24) as u32,
                color: item["color"].as_str().unwrap_or("#FFFFFF").to_string(),
            }))
        }
        "" => {
            // Sem type, mas tem start/end → assume cut.
            if parse_time_value(&item["start_time"]).is_some()
                && parse_time_value(&item["end_time"]).is_some()
            {
                return coerce_action_object(
                    &json!({
                        "type": "cut",
                        "start_time": item["start_time"],
                        "end_time": item["end_time"]
                    }),
                    prompt,
                );
            }
            Ok(None)
        }
        other => Err(format!("type de action desconhecido: {other}")),
    }
}

fn parse_time_value(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(n) = v.as_i64() {
        return Some(n as f64);
    }
    if let Some(s) = v.as_str() {
        return parse_timestamp(s);
    }
    None
}

/// Aceita "120", "120.5", "2:00", "02:30", "1:02:03".
fn parse_timestamp(raw: &str) -> Option<f64> {
    let s = raw.trim().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    if let Ok(secs) = s.parse::<f64>() {
        return Some(secs);
    }

    let parts: Vec<&str> = s.split(':').collect();
    match parts.as_slice() {
        [m, sec] => {
            let minutes: f64 = m.parse().ok()?;
            let seconds: f64 = sec.parse().ok()?;
            Some(minutes * 60.0 + seconds)
        }
        [h, m, sec] => {
            let hours: f64 = h.parse().ok()?;
            let minutes: f64 = m.parse().ok()?;
            let seconds: f64 = sec.parse().ok()?;
            Some(hours * 3600.0 + minutes * 60.0 + seconds)
        }
        _ => None,
    }
}

fn heuristic_plan(prompt: &str, source_video: &str) -> Result<EditPlan, String> {
    let actions = heuristic_actions(prompt)?;
    Ok(EditPlan {
        version: "1.0".into(),
        source_video: source_video.to_string(),
        output_name: "video_editado.mp4".into(),
        settings: EditSettings {
            resolution: "1080p".into(),
            fps: 30,
        },
        actions,
    })
}

fn heuristic_actions(prompt: &str) -> Result<Vec<EditAction>, String> {
    let mut actions = Vec::new();
    if let Some(cut) = heuristic_cut(prompt) {
        actions.push(cut);
    }
    if let Some(concat) = heuristic_concat(prompt) {
        actions.push(concat);
    }
    if let Some(text) = heuristic_text(prompt) {
        actions.push(text);
    }
    if actions.is_empty() {
        return Err(
            "não foi possível inferir actions a partir do prompt (cut/concat/text_overlay)".into(),
        );
    }
    Ok(actions)
}

fn heuristic_cut(prompt: &str) -> Option<EditAction> {
    let lower = prompt.to_lowercase();
    let looks_like_cut = ["cort", "trim", "recort", "do minuto", "de ", "até", "ate"]
        .iter()
        .any(|k| lower.contains(k));
    if !looks_like_cut {
        return None;
    }

    // Captura pares de timestamps no prompt.
    let times = extract_timestamps(prompt);
    if times.len() >= 2 {
        let start_time = times[0];
        let end_time = times[1];
        if end_time > start_time {
            return Some(EditAction::Cut {
                start_time,
                end_time,
            });
        }
    }
    None
}

fn heuristic_concat(prompt: &str) -> Option<EditAction> {
    let lower = prompt.to_lowercase();
    if !(lower.contains("junt") || lower.contains("uni") || lower.contains("concat")) {
        return None;
    }

    let mut videos = Vec::new();
    for token in prompt.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '_' && c != '-' && c != '/' && c != '\\' && c != ':');
        if cleaned.to_lowercase().ends_with(".mp4")
            || cleaned.to_lowercase().ends_with(".mov")
            || cleaned.to_lowercase().ends_with(".mkv")
        {
            videos.push(cleaned.to_string());
        }
    }
    if videos.len() >= 2 {
        Some(EditAction::Concat { videos })
    } else {
        None
    }
}

fn heuristic_text(prompt: &str) -> Option<EditAction> {
    let lower = prompt.to_lowercase();
    if !(lower.contains("texto")
        || lower.contains("legenda")
        || lower.contains("overlay")
        || lower.contains("escrev")
        || lower.contains("adicion"))
    {
        // Só extrai texto se houver aspas, mesmo sem verbo claro.
        if !prompt.contains('"') && !prompt.contains('“') {
            return None;
        }
    }

    let content = extract_quoted(prompt)?;
    let times = extract_timestamps(prompt);
    let start_time = times.first().copied().unwrap_or(0.0);
    Some(EditAction::TextOverlay {
        content,
        start_time,
        duration: 3.0,
        position: default_position(),
        font_size: default_font_size(),
        color: default_color(),
    })
}

fn extract_quoted(prompt: &str) -> Option<String> {
    for (open, close) in [('"', '"'), ('“', '”'), ('\'', '\'')] {
        if let Some(start) = prompt.find(open) {
            let rest = &prompt[start + open.len_utf8()..];
            if let Some(end) = rest.find(close) {
                let value = rest[..end].trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn extract_timestamps(prompt: &str) -> Vec<f64> {
    let mut times = Vec::new();
    let mut current = String::new();

    let push_current = |current: &mut String, times: &mut Vec<f64>| {
        if !current.is_empty() {
            if let Some(t) = parse_timestamp(current) {
                times.push(t);
            }
            current.clear();
        }
    };

    for ch in prompt.chars() {
        if ch.is_ascii_digit() || ch == ':' || ch == '.' || ch == ',' {
            current.push(ch);
        } else {
            // Sufixo "s" / "seg" é ignorado pelo delimitador.
            push_current(&mut current, &mut times);
        }
    }
    push_current(&mut current, &mut times);

    // Filtra números irrelevantes demais (ex.: fps soltos) mantendo pares típicos de corte.
    times
}

fn strip_code_fence(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        return rest.strip_suffix("```").unwrap_or(rest).trim();
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        return rest.strip_suffix("```").unwrap_or(rest).trim();
    }
    trimmed
}

fn validate_plan(plan: &mut EditPlan, source_video: &str) -> Result<(), String> {
    if plan.version.trim().is_empty() {
        plan.version = "1.0".into();
    }
    if plan.source_video.trim().is_empty() {
        plan.source_video = source_video.to_string();
    }
    if plan.output_name.trim().is_empty() {
        plan.output_name = "video_editado.mp4".into();
    }
    if plan.settings.resolution.trim().is_empty() {
        plan.settings.resolution = "1080p".into();
    }
    if plan.settings.fps == 0 {
        plan.settings.fps = 30;
    }
    if plan.actions.is_empty() {
        return Err("O plano não contém actions".into());
    }

    for action in &plan.actions {
        match action {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                if *end_time <= *start_time {
                    return Err(format!(
                        "cut inválido: end_time ({end_time}) deve ser > start_time ({start_time})"
                    ));
                }
            }
            EditAction::Concat { videos } => {
                if videos.len() < 2 {
                    return Err("concat requer pelo menos 2 vídeos".into());
                }
            }
            EditAction::TextOverlay {
                content,
                duration,
                ..
            } => {
                if content.trim().is_empty() {
                    return Err("text_overlay.content não pode ser vazio".into());
                }
                if *duration <= 0.0 {
                    return Err("text_overlay.duration deve ser > 0".into());
                }
            }
        }
    }

    let _: Value = serde_json::to_value(plan).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mm_ss() {
        assert_eq!(parse_timestamp("2:00"), Some(120.0));
        assert_eq!(parse_timestamp("2:30"), Some(150.0));
        assert_eq!(parse_timestamp("1:02:03"), Some(3723.0));
    }

    #[test]
    fn repairs_bare_cut_from_prompt() {
        let prompt = "Faça um corte do minuto 2:00 até 2:30";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video.mp4",
          "output_name": "out.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [ "cut" ]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 120.0);
                assert_eq!(*end_time, 150.0);
            }
            _ => panic!("expected cut"),
        }
    }
}
