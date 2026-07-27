use crate::ollama::{MODEL, client, heuristics};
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

const LAST_N_ERROR: &str = "Cutting the last N seconds requires knowing the video duration (not available in this MVP yet).";

const SYSTEM_PROMPT: &str = r##"
You are a compiler: turn a video-editing request into a single EditPlan JSON object.
Reply with ONLY one valid JSON object (no markdown, no comments, no extra text).

The user request may be in ANY language (Portuguese, English, Spanish, etc.).
Understand the intent, then emit the English-field EditPlan schema below.

## Contract
{
  "version": "1.0",
  "source_video": "<string>",
  "output_name": "video_editado.mp4",
  "settings": { "resolution": "1080p", "fps": 30 },
  "actions": [ /* only what the real request asks for */ ]
}

## Allowed actions (never mix fields across types)
1) cut — required: type, start_time, end_time (numbers in seconds). Forbidden: videos, content.
2) concat — required: type, videos (array with >= 2 paths).
3) text_overlay — required: type, content, start_time, duration. Optional: position, font_size, color.

## Time rules (language-agnostic)
- Convert everything to seconds. 1 minute = 60 seconds. 1 hour = 3600 seconds.
- Convert mm:ss and hh:mm:ss to seconds (2:00 = 120, 1:02:03 = 3723).
- "first N seconds/minutes" (any language) → cut start_time=0, end_time=N in seconds (2 minutes → end_time=120).
- Prefix paraphrases (same meaning): "N minutes/seconds initial/opening/from the start",
  "N minutos/segundos iniciais", "os N minutos do início" → cut start_time=0, end_time in seconds
  (3 minutes → end_time=180).
- Singular with no number: "first minute" / "primeiro minuto" → cut start_time=0, end_time=60.
- "from A to B" / "between A and B" / "at A until B" / "em A até B" → cut start_time=A, end_time=B
  (A/B already in seconds, or convert mm:ss). Example: "corte em 2:50 até 2:55" → 170..175.
  Wrong: start_time=0 (do not drop the start timestamp).
- Clock indexes: "minute N" / "minuto N" (bare integer, not mm:ss) means N minutes from the start → ALWAYS N*60 seconds.
  "até", "ao", "to" are the same range connectors.
  Example: "from minute 3 to minute 4" / "do minuto 3 até o 4" / "do minuto 2 ao 4" → start_time=N*60, end_time=M*60
  (minuto 2 ao 4 → 120 and 240). Wrong: start_time=2, end_time=4.
- "starting at A for duration D" → cut start_time=A, end_time=A+D.
- If video_duration_seconds is null and the request means "last N" / end-relative trim: do NOT invent times. Return actions: [] and do not guess start/end.

## Anti-hallucination
- Include ONLY actions present in the Real request.
- Do not copy few-shots. Do not invent text_overlay or concat.
- Use source_video from context. Default output_name: video_editado.mp4. Default settings: 1080p / 30.
- If the request is about cutting / trimming / first N / opening N / initial N / from A to B → type must be "cut". NEVER use concat for that.
- concat ONLY when the user asks to join/merge two or more distinct video files by name/path,
  OR the Real request clearly names two or more media files to combine.
  Copy the exact filenames/paths from the Real request into "videos". Never invent video1.mp4 / video2.mp4.
  Wrong: videos=["video1.mp4","video2.mp4"] when the user said abc.mp4 and xyz.mkv.
- text_overlay when the user asks for on-screen text/caption/subtitle/legenda (any language).
  Use the exact words from the request as content (quoted or after "escrito"/"text").
  Convert mm:ss start times to seconds. Map "bottom/debaixo" → position bottom_center.
  Never use concat for a text-only request.
  Wrong: inventing concat when the user asked to insert text.

## Few-shots (reference only — do NOT copy into the real answer)
Input: cut the first 30 seconds
Output actions: [{"type":"cut","start_time":0,"end_time":30}]
(wrong: concat)

Input: cut the first minute
Output actions: [{"type":"cut","start_time":0,"end_time":60}]

Input: cut the opening 3 minutes
Output actions: [{"type":"cut","start_time":0,"end_time":180}]

Input: keep the initial 3 minutes
Output actions: [{"type":"cut","start_time":0,"end_time":180}]

Input: cut from 2:00 to 2:30
Output actions: [{"type":"cut","start_time":120,"end_time":150}]

Input: cut at 2:50 until 2:55
Output actions: [{"type":"cut","start_time":170,"end_time":175}]
(wrong: start_time=0, end_time=175)

Input: cut from minute 3 to minute 4
Output actions: [{"type":"cut","start_time":180,"end_time":240}]
(wrong: start_time=3, end_time=4)

Input: cut from minute 2 to 4
Output actions: [{"type":"cut","start_time":120,"end_time":240}]
(wrong: start_time=2, end_time=4)

Input: join intro.mp4 and outro.mp4
Output actions: [{"type":"concat","videos":["intro.mp4","outro.mp4"]}]

Input: join abc.mp4 and xyz.mkv
Output actions: [{"type":"concat","videos":["abc.mp4","xyz.mkv"]}]
(wrong: video1.mp4 / video2.mp4)

Input: add the text "End" at 10 seconds for 3 seconds
Output actions: [{"type":"text_overlay","content":"End","start_time":10,"duration":3,"position":"bottom_center","font_size":24,"color":"#FFFFFF"}]

Input: insert text Bom dia at 2:30 for 5 seconds at the bottom, font size 22, color #000000
Output actions: [{"type":"text_overlay","content":"Bom dia","start_time":150,"duration":5,"position":"bottom_center","font_size":22,"color":"#000000"}]
(wrong: concat)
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
                        "items": {
                            "oneOf": [
                                {
                                    "type": "object",
                                    "required": ["type", "start_time", "end_time"],
                                    "properties": {
                                        "type": { "const": "cut" },
                                        "start_time": { "type": "number" },
                                        "end_time": { "type": "number" }
                                    },
                                    "additionalProperties": false
                                },
                                {
                                    "type": "object",
                                    "required": ["type", "videos"],
                                    "properties": {
                                        "type": { "const": "concat" },
                                        "videos": {
                                            "type": "array",
                                            "minItems": 2,
                                            "items": { "type": "string" }
                                        }
                                    },
                                    "additionalProperties": false
                                },
                                {
                                    "type": "object",
                                    "required": ["type", "content", "start_time", "duration"],
                                    "properties": {
                                        "type": { "const": "text_overlay" },
                                        "content": { "type": "string" },
                                        "start_time": { "type": "number" },
                                        "duration": { "type": "number" },
                                        "position": { "type": "string" },
                                        "font_size": { "type": "number" },
                                        "color": { "type": "string" }
                                    },
                                    "additionalProperties": false
                                }
                            ]
                        }
                    }
                }
            })
        })
        .clone()
}

fn build_user_message(prompt: &str, source_video: &str) -> String {
    format!(
        "Context:\n\
         - source_video: {source_video}\n\
         - video_duration_seconds: null\n\
         - output_name: video_editado.mp4\n\
         - settings: {{\"resolution\":\"1080p\",\"fps\":30}}\n\n\
         Real request (any language). Answer ONLY this request; ignore system few-shots:\n\
         {prompt}"
    )
}

fn build_retry_message(first_err: &str) -> String {
    let mut msg = format!(
        "Your previous JSON is invalid.\n\
         Errors: {first_err}\n\
         Fix it and return ONLY the full EditPlan object.\n\
         Reminders: cut needs start_time and end_time (numbers in seconds; 1 minute = 60); \
         never put videos on cut; \
         do NOT use concat if the request is a trim/cut (first N / opening N / initial N / from A to B); \
         convert minutes to seconds (3 minutes → end_time=180); \
         do not invent text_overlay; if the request is last-N and video_duration_seconds is null, actions must be []."
    );
    if first_err.contains("concat") {
        msg.push_str(
            "\nThis request is a trim/cut, not a join: emit type \"cut\" only; do not use concat.",
        );
    }
    msg
}

pub async fn plan_edit(prompt: String, source_video: String) -> Result<EditPlan, String> {
    if prompt.trim().is_empty() {
        return Err("prompt não pode ser vazio".into());
    }
    if source_video.trim().is_empty() {
        return Err("source_video não pode ser vazio".into());
    }

    // Sem duração do vídeo, "últimos N" não é resolvível — erro claro antes do modelo.
    if needs_video_duration(&prompt) {
        return Err(LAST_N_ERROR.into());
    }

    let user = build_user_message(&prompt, &source_video);
    let schema = response_schema();

    let mut messages = vec![
        json!({ "role": "system", "content": SYSTEM_PROMPT }),
        json!({ "role": "user", "content": user }),
    ];

    let content = client::chat_json_schema_messages(MODEL, schema.clone(), messages.clone()).await?;
    let cleaned = strip_code_fence(&content).to_string();

    match parse_plan_flexible(&cleaned, &prompt, &source_video) {
        Ok(plan) => Ok(plan),
        Err(first_err) => {
            // 1 retry com feedback de validação.
            messages.push(json!({ "role": "assistant", "content": cleaned }));
            messages.push(json!({
                "role": "user",
                "content": build_retry_message(&first_err)
            }));

            let retry_content =
                client::chat_json_schema_messages(MODEL, schema, messages).await?;
            let retry_cleaned = strip_code_fence(&retry_content).to_string();

            match parse_plan_flexible(&retry_cleaned, &prompt, &source_video) {
                Ok(plan) => Ok(plan),
                Err(second_err) => {
                    // Fallback heurístico só se o JSON for irrecuperável.
                    if let Ok(mut fallback) = heuristic_plan(&prompt, &source_video) {
                        validate_plan(&mut fallback, &source_video)?;
                        eprintln!(
                            "[ollama] invalid JSON after retry ({second_err}); using heuristic fallback"
                        );
                        return Ok(fallback);
                    }

                    if needs_video_duration(&prompt) {
                        return Err(LAST_N_ERROR.into());
                    }

                    Err(format!(
                        "Invalid model JSON: {second_err}\nReceived:\n{retry_cleaned}"
                    ))
                }
            }
        }
    }
}

/// Requests that depend on the video end without a known duration.
pub fn needs_video_duration(prompt: &str) -> bool {
    let lower = normalize_intent(prompt);

    let markers = [
        // PT
        "ultimos",
        "ultimo",
        "ultimas",
        "ultima",
        "final do video",
        "fim do video",
        "no final",
        "do final",
        "para o final",
        // EN
        "last ",
        "last few",
        "final seconds",
        "end of the video",
        "at the end",
        "from the end",
        // ES
        "ultimos ",
        "al final",
        "del final",
        // FR
        "derniers",
        "derniere",
        "a la fin",
        // DE
        "letzten",
        "letzte ",
        "am ende",
    ];
    markers.iter().any(|m| lower.contains(m))
}

/// Parse Ollama-first: usa o JSON do modelo quando válido; reparo mínimo de gaps; heurística só no fallback externo.
fn parse_plan_flexible(
    raw: &str,
    prompt: &str,
    source_video: &str,
) -> Result<EditPlan, String> {
    let value: Value =
        serde_json::from_str(raw).map_err(|e| format!("malformed JSON: {e}"))?;

    // Modelo pode devolver actions: [] para "últimos N".
    if value["actions"]
        .as_array()
        .is_some_and(|a| a.is_empty())
        && needs_video_duration(prompt)
    {
        return Err(LAST_N_ERROR.into());
    }

    let mut actions = parse_actions_value(&value["actions"], prompt)?;

    if actions.is_empty() {
        // Reparo de último recurso só se o modelo não entregou actions usáveis.
        if needs_video_duration(prompt) {
            return Err(LAST_N_ERROR.into());
        }
        actions = heuristic_actions(prompt).map_err(|e| e)?;
    }

    // Remove alucinações de tipo (ex.: pedido de cut → modelo devolve concat).
    actions = reconcile_actions_with_intent(prompt, actions)?;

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
        // Sempre o caminho informado pelo app — o 0.5b costuma truncar/inventar nomes.
        source_video: source_video.to_string(),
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

/// Garante que as actions batem com a intenção do prompt.
/// Não sobrescreve um `cut` válido do modelo; remove/insere tipos claramente alucinados.
fn reconcile_actions_with_intent(
    prompt: &str,
    actions: Vec<EditAction>,
) -> Result<Vec<EditAction>, String> {
    let cut_from_prompt = heuristic_cut(prompt);
    let wants_cut = cut_from_prompt.is_some() || prompt_suggests_cut(prompt);
    let wants_concat = heuristic_concat(prompt).is_some() || prompt_suggests_concat(prompt);
    let wants_text = heuristic_text(prompt).is_some() || prompt_suggests_text(prompt);

    let has_cut = actions.iter().any(|a| matches!(a, EditAction::Cut { .. }));
    let has_concat = actions.iter().any(|a| matches!(a, EditAction::Concat { .. }));
    let has_text = actions
        .iter()
        .any(|a| matches!(a, EditAction::TextOverlay { .. }));

    let mut mismatches = Vec::new();
    if has_concat && !wants_concat {
        mismatches.push(
            "request does not ask to join/concat videos, but JSON contains \"concat\"".to_string(),
        );
    }
    if has_text && !wants_text {
        mismatches.push(
            "request does not ask for text/caption, but JSON contains \"text_overlay\"".to_string(),
        );
    }
    if wants_cut && !has_cut {
        mismatches.push("request asks for a cut/trim, but JSON has no \"cut\"".to_string());
    }
    if wants_text && !has_text {
        mismatches.push(
            "request asks for on-screen text, but JSON has no \"text_overlay\"".to_string(),
        );
    }
    if wants_concat && !has_concat {
        mismatches.push(
            "request asks to join/concat videos, but JSON has no \"concat\"".to_string(),
        );
    }

    if !mismatches.is_empty() {
        let text_from_prompt = heuristic_text(prompt);
        let concat_from_prompt = heuristic_concat(prompt);

        let mut repaired: Vec<EditAction> = actions
            .into_iter()
            .filter(|a| match a {
                EditAction::Cut { .. } => wants_cut || cut_from_prompt.is_some(),
                EditAction::Concat { .. } => wants_concat,
                EditAction::TextOverlay { .. } => wants_text,
            })
            .collect();

        if let Some(cut) = cut_from_prompt {
            if !repaired.iter().any(|a| matches!(a, EditAction::Cut { .. })) {
                repaired.insert(0, cut);
            }
        }
        if let Some(text) = text_from_prompt {
            if !repaired
                .iter()
                .any(|a| matches!(a, EditAction::TextOverlay { .. }))
            {
                repaired.push(text);
            }
        }
        if let Some(concat) = concat_from_prompt {
            if !repaired
                .iter()
                .any(|a| matches!(a, EditAction::Concat { .. }))
            {
                repaired.push(concat);
            }
        }

        if repaired.is_empty() {
            return Err(mismatches.join("; "));
        }
        eprintln!(
            "[ollama] reconciled actions with request intent ({})",
            mismatches.join("; ")
        );
        return Ok(repair_cut_times(prompt, repaired));
    }

    Ok(repair_cut_times(prompt, actions))
}

fn repair_cut_times(prompt: &str, actions: Vec<EditAction>) -> Vec<EditAction> {
    let actions = repair_minute_clock_cut_scale(prompt, actions);
    let actions = repair_dropped_range_start(prompt, actions);
    repair_concat_video_paths(prompt, actions)
}

/// Prefer real media paths from the prompt over hallucinated video1.mp4 names.
fn repair_concat_video_paths(prompt: &str, actions: Vec<EditAction>) -> Vec<EditAction> {
    let paths = heuristics::extract_media_paths(prompt);
    if paths.len() < 2 {
        return actions;
    }
    replace_concat_videos(actions, paths)
}

fn replace_concat_videos(actions: Vec<EditAction>, real: Vec<String>) -> Vec<EditAction> {
    let mut changed = false;
    let out: Vec<EditAction> = actions
        .into_iter()
        .map(|action| match action {
            EditAction::Concat { videos } if videos != real => {
                changed = true;
                EditAction::Concat {
                    videos: real.clone(),
                }
            }
            other => other,
        })
        .collect();
    if changed {
        eprintln!("[ollama] repaired concat videos from prompt → {real:?}");
    }
    out
}

/// When the model collapses "from A to B" into "until B" (start_time=0), restore A.
fn repair_dropped_range_start(prompt: &str, actions: Vec<EditAction>) -> Vec<EditAction> {
    let Some((hs, he)) = heuristics::infer_cut(prompt) else {
        return actions;
    };
    if hs <= 0.0 {
        return actions;
    }

    let mut changed = false;
    let out: Vec<EditAction> = actions
        .into_iter()
        .map(|action| match action {
            EditAction::Cut {
                start_time,
                end_time,
            } if start_time == 0.0 && (end_time - he).abs() < 1e-6 =>
            {
                changed = true;
                EditAction::Cut {
                    start_time: hs,
                    end_time: he,
                }
            }
            other => other,
        })
        .collect();

    if changed {
        eprintln!(
            "[ollama] repaired cut that dropped range start → {hs}..{he}"
        );
    }
    out
}

/// When the model emits minute clock indexes as seconds (3..4 instead of 180..240),
/// scale using the heuristic cut if it matches start*60 / end*60.
fn repair_minute_clock_cut_scale(prompt: &str, actions: Vec<EditAction>) -> Vec<EditAction> {
    if !prompt_has_minute_clock_index(prompt) {
        return actions;
    }
    let Some((hs, he)) = heuristics::infer_cut(prompt) else {
        return actions;
    };

    let mut changed = false;
    let out: Vec<EditAction> = actions
        .into_iter()
        .map(|action| match action {
            EditAction::Cut {
                start_time,
                end_time,
            } if (start_time * 60.0 - hs).abs() < 1e-6
                && (end_time * 60.0 - he).abs() < 1e-6 =>
            {
                changed = true;
                EditAction::Cut {
                    start_time: hs,
                    end_time: he,
                }
            }
            other => other,
        })
        .collect();

    if changed {
        eprintln!(
            "[ollama] repaired cut minute-clock indexes used as seconds → {hs}..{he}"
        );
    }
    out
}

fn prompt_has_minute_clock_index(prompt: &str) -> bool {
    let lower = normalize_intent(prompt);
    for marker in ["minuto ", "minute "] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if after.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                // mm:ss is fine; repair only triggers when model times * 60 match heuristic.
                return true;
            }
        }
    }
    false
}

fn prompt_suggests_cut(prompt: &str) -> bool {
    let lower = normalize_intent(prompt);
    [
        // PT
        "cort",
        "recort",
        "primeir",
        "trecho",
        "pedaco",
        " ate ",
        "entre ",
        // EN
        "cut",
        "trim",
        "clip",
        "first ",
        "firsts",
        "from ",
        " until ",
        " between ",
        // ES
        "cortar",
        "recortar",
        "primeros",
        "primeras",
        "entre ",
        // FR
        "couper",
        "decouper",
        "premiers",
        "premieres",
        // DE
        "schneiden",
        "erste ",
        "ersten ",
    ]
    .iter()
    .any(|k| lower.contains(k))
        && !prompt_suggests_concat(&lower)
}

fn prompt_suggests_concat(prompt: &str) -> bool {
    heuristics::suggests_concat(prompt)
}

fn prompt_suggests_text(prompt: &str) -> bool {
    heuristics::suggests_text(prompt)
}

fn normalize_intent(prompt: &str) -> String {
    prompt
        .to_lowercase()
        .replace('á', "a")
        .replace('à', "a")
        .replace('ã', "a")
        .replace('â', "a")
        .replace('é', "e")
        .replace('ê', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ô', "o")
        .replace('õ', "o")
        .replace('ú', "u")
        .replace('ç', "c")
}

fn parse_actions_value(actions: &Value, prompt: &str) -> Result<Vec<EditAction>, String> {
    let Some(items) = actions.as_array() else {
        return Ok(vec![]);
    };

    let mut out = Vec::new();
    let mut errors = Vec::new();

    for item in items {
        if let Some(kind) = item.as_str() {
            match repair_bare_action(kind, prompt) {
                Ok(acts) => out.extend(acts),
                Err(e) => errors.push(e),
            }
            continue;
        }

        // Preferir deserialize tipado (respeita o schema oneOf).
        if let Ok(action) = serde_json::from_value::<EditAction>(item.clone()) {
            out.push(action);
            continue;
        }

        match coerce_action_object(item, prompt) {
            Ok(Some(action)) => out.push(action),
            Ok(None) => {
                errors.push(format!("incomplete or invalid action: {item}"));
            }
            Err(e) => errors.push(e),
        }
    }

    if out.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(out)
}

fn repair_bare_action(kind: &str, prompt: &str) -> Result<Vec<EditAction>, String> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "cut" | "corte" | "trim" => {
            if let Some(action) = heuristic_cut(prompt) {
                Ok(vec![action])
            } else if needs_video_duration(prompt) {
                Err(LAST_N_ERROR.into())
            } else {
                Err(
                    "action \"cut\" was a bare string; JSON is missing start_time/end_time"
                        .into(),
                )
            }
        }
        "concat" | "juntar" | "merge" | "join" => {
            if let Some(action) = heuristic_concat(prompt) {
                Ok(vec![action])
            } else {
                Err("incomplete \"concat\" action (videos needs >= 2 items)".into())
            }
        }
        "text_overlay" | "text" | "texto" | "legenda" | "caption" | "subtitle" => {
            if let Some(action) = heuristic_text(prompt) {
                Ok(vec![action])
            } else {
                Err(
                    "incomplete \"text_overlay\" action (content/start_time/duration)".into(),
                )
            }
        }
        other => Err(format!("unknown action string: {other}")),
    }
}

/// Reparo mínimo de gaps — não sobrescreve tempos válidos do modelo com heurística.
fn coerce_action_object(item: &Value, prompt: &str) -> Result<Option<EditAction>, String> {
    let type_name = item
        .get("type")
        .and_then(|v| v.as_str())
        .or_else(|| item.get("action").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_ascii_lowercase();

    match type_name.as_str() {
        "cut" | "corte" => {
            // Ignora campos estranhos (videos) e tenta montar cut só com tempos.
            let start = parse_time_value(&item["start_time"])
                .or_else(|| parse_time_value(&item["start"]));
            let end = parse_time_value(&item["end_time"])
                .or_else(|| parse_time_value(&item["end"]))
                .or_else(|| {
                    let duration = parse_time_value(&item["duration"])?;
                    Some(start? + duration)
                });

            match (start, end) {
                (Some(start_time), Some(end_time)) if end_time > start_time => {
                    Ok(Some(EditAction::Cut {
                        start_time,
                        end_time,
                    }))
                }
                _ => {
                    // Gap: tenta heurística só para completar este cut.
                    if let Some(action) = heuristic_cut(prompt) {
                        Ok(Some(action))
                    } else if needs_video_duration(prompt) {
                        Err(LAST_N_ERROR.into())
                    } else {
                        Err(
                            "incomplete cut: needs start_time and end_time (numbers in seconds)"
                                .into(),
                        )
                    }
                }
            }
        }
        "concat" | "juntar" => {
            let videos = item["videos"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .filter(|s| !s.is_empty() && s != ".mp4")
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
        other => Err(format!("unknown action type: {other}")),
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
            "could not infer actions from prompt (cut/concat/text_overlay)".into(),
        );
    }
    Ok(actions)
}

fn heuristic_cut(prompt: &str) -> Option<EditAction> {
    heuristics::infer_cut(prompt).map(|(start_time, end_time)| EditAction::Cut {
        start_time,
        end_time,
    })
}

fn heuristic_concat(prompt: &str) -> Option<EditAction> {
    heuristics::infer_concat(prompt).map(|videos| EditAction::Concat { videos })
}

fn heuristic_text(prompt: &str) -> Option<EditAction> {
    heuristics::infer_text_overlay(prompt).map(|t| EditAction::TextOverlay {
        content: t.content,
        start_time: t.start_time,
        duration: t.duration,
        position: t.position,
        font_size: t.font_size,
        color: t.color,
    })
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
        return Err("plan has no actions".into());
    }

    for action in &plan.actions {
        match action {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                if *end_time <= *start_time {
                    return Err(format!(
                        "invalid cut: end_time ({end_time}) must be > start_time ({start_time})"
                    ));
                }
            }
            EditAction::Concat { videos } => {
                if videos.len() < 2 {
                    return Err("concat requires at least 2 videos".into());
                }
            }
            EditAction::TextOverlay {
                content,
                duration,
                ..
            } => {
                if content.trim().is_empty() {
                    return Err("text_overlay.content cannot be empty".into());
                }
                if *duration <= 0.0 {
                    return Err("text_overlay.duration must be > 0".into());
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
    fn detects_last_n_needs_duration() {
        assert!(needs_video_duration("corte os ultimos 37 segundos"));
        assert!(needs_video_duration("corte os últimos 37 segundos"));
        assert!(needs_video_duration("cut the last 37 seconds"));
        assert!(!needs_video_duration("corte os primeiros 25 segundos"));
        assert!(!needs_video_duration("corte de 2:00 até 2:30"));
        assert!(!needs_video_duration("cut the first 30 seconds"));
    }

    #[test]
    fn model_valid_cut_not_overridden_by_heuristic() {
        // Modelo devolve 0..40; heurística de "primeiros 30" seria 0..30.
        // Ollama-first: respeita o JSON válido do modelo.
        let prompt = "corte os primeiros 30 segundos";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video.mp4",
          "output_name": "out.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{ "type": "cut", "start_time": 0, "end_time": 40 }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 0.0);
                assert_eq!(*end_time, 40.0);
            }
            _ => panic!("expected cut"),
        }
    }

    #[test]
    fn repairs_incomplete_cut_missing_end_via_heuristic() {
        let prompt = "corte os primeiros 30 segundos do vídeo";
        let raw = r#"{
          "version": "1.0",
          "source_video": "caminho/para/video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "fps": 30, "resolution": "1080p" },
          "actions": [{
            "type": "cut",
            "start_time": 90,
            "videos": ["caminho/para/video_input.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 0.0);
                assert_eq!(*end_time, 30.0);
            }
            _ => panic!("expected cut"),
        }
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

    #[test]
    fn empty_actions_for_last_n_returns_clear_error() {
        let prompt = "corte os últimos 37 segundos";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video.mp4",
          "output_name": "out.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": []
        }"#;
        let err = parse_plan_flexible(raw, prompt, "video.mp4").unwrap_err();
        assert!(err.contains("video duration"));
    }

    #[test]
    fn keeps_model_text_overlay_when_valid() {
        // Ollama-first: se o modelo incluir text_overlay válido, mantém (anti-leak é via prompt).
        let prompt = "corte os primeiros 25 segundos e coloca o texto \"Oi\" no início";
        let raw = r##"{
          "version": "1.0",
          "source_video": "video.mp4",
          "output_name": "out.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [
            { "type": "cut", "start_time": 0, "end_time": 25 },
            {
              "type": "text_overlay",
              "content": "Oi",
              "start_time": 0,
              "duration": 3,
              "position": "bottom_center",
              "font_size": 24,
              "color": "#FFFFFF"
            }
          ]
        }"##;
        let plan = parse_plan_flexible(raw, prompt, "video.mp4").unwrap();
        assert_eq!(plan.actions.len(), 2);
    }

    #[test]
    fn repairs_concat_hallucination_on_cut_prompt() {
        let prompt = "corte os primeiros 25 segundos";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video_input.mp4", "video_input_1.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        assert_eq!(plan.source_video, "caminho/para/video_input.mp4");
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 0.0);
                assert_eq!(*end_time, 25.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn repairs_concat_hallucination_on_first_minute() {
        let prompt = "corte o primeiro minuto";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video_editado.mp4", "video_editado.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video.mp4").unwrap();
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 0.0);
                assert_eq!(*end_time, 60.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn repairs_concat_hallucination_on_initial_minutes() {
        let prompt = "corte os 3 minutos iniciais";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video_editado.mp4", "video_editado.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video.mp4").unwrap();
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 0.0);
                assert_eq!(*end_time, 180.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn repairs_minute_clock_indexes_used_as_seconds() {
        let prompt = "corte do minuto 3 até o 4";
        let raw = r#"{
          "version": "1.0",
          "source_video": "caminho/para/video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{ "type": "cut", "start_time": 3, "end_time": 4 }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 180.0);
                assert_eq!(*end_time, 240.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn repairs_minute_clock_ao_connector() {
        let prompt = "corte do minuto 2 ao 4";
        let raw = r#"{
          "version": "1.0",
          "source_video": "caminho/para/video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{ "type": "cut", "start_time": 2, "end_time": 4 }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 120.0);
                assert_eq!(*end_time, 240.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn repairs_dropped_mmss_range_start() {
        let prompt = "corte em 2:50 até 2:55";
        let raw = r#"{
          "version": "1.0",
          "source_video": "caminho/para/video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{ "type": "cut", "start_time": 0, "end_time": 175 }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Cut {
                start_time,
                end_time,
            } => {
                assert_eq!(*start_time, 170.0);
                assert_eq!(*end_time, 175.0);
            }
            other => panic!("expected cut, got {other:?}"),
        }
    }

    #[test]
    fn accepts_concat_when_two_files_named_without_verb() {
        let prompt = "o video abc.mp4 e o xyz.mkv";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video1.mp4", "video2.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video_input.mp4").unwrap();
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            EditAction::Concat { videos } => {
                assert_eq!(videos, &vec!["abc.mp4".to_string(), "xyz.mkv".to_string()]);
            }
            other => panic!("expected concat, got {other:?}"),
        }
    }

    #[test]
    fn repairs_concat_hallucinated_filenames() {
        let prompt = "juntar abc.mp4 e xyz.mkv";
        let raw = r#"{
          "version": "1.0",
          "source_video": "video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video1.mp4", "video2.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "video_input.mp4").unwrap();
        match &plan.actions[0] {
            EditAction::Concat { videos } => {
                assert_eq!(videos, &vec!["abc.mp4".to_string(), "xyz.mkv".to_string()]);
            }
            other => panic!("expected concat, got {other:?}"),
        }
    }

    #[test]
    fn repairs_concat_hallucination_on_text_overlay_prompt() {
        let prompt = "Insira um texto escrito Bom dia em 2:30 com 5 segundos de duração, na parte debaixo da tela, com o tamanho da fonte 22 e cor #00000";
        let raw = r#"{
          "version": "1.0",
          "source_video": "caminho/para/video_input.mp4",
          "output_name": "video_editado.mp4",
          "settings": { "resolution": "1080p", "fps": 30 },
          "actions": [{
            "type": "concat",
            "videos": ["video_input.mp4", "video_end_1.mp4"]
          }]
        }"#;
        let plan = parse_plan_flexible(raw, prompt, "caminho/para/video_input.mp4").unwrap();
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            EditAction::TextOverlay {
                content,
                start_time,
                duration,
                position,
                font_size,
                color,
            } => {
                assert_eq!(content, "Bom dia");
                assert_eq!(*start_time, 150.0);
                assert_eq!(*duration, 5.0);
                assert_eq!(position, "bottom_center");
                assert_eq!(*font_size, 22);
                assert_eq!(color, "#000000");
            }
            other => panic!("expected text_overlay, got {other:?}"),
        }
    }
}
