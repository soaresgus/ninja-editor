//! Text overlay heuristic from natural-language prompts (PT/EN).
//!
//! Safety net when the model invents concat/cut or omits content/timing/style.

#[derive(Debug, Clone, PartialEq)]
pub struct InferredTextOverlay {
    pub content: String,
    pub start_time: f64,
    pub duration: f64,
    pub position: String,
    pub font_size: u32,
    pub color: String,
}

/// True when the prompt asks for on-screen text / caption.
pub fn suggests_text(prompt: &str) -> bool {
    let lower = normalize(prompt);
    [
        "texto",
        "legenda",
        "overlay",
        "escrev",
        "escrito",
        "insira",
        "inserir",
        "inser ",
        "adicion",
        "coloque",
        "colocar",
        "caption",
        "subtitle",
        "title text",
        "add text",
        "put text",
        "insert text",
        "on-screen text",
        "onscreen text",
    ]
    .iter()
    .any(|k| lower.contains(k))
        || prompt.contains('"')
        || prompt.contains('“')
}

pub fn infer_text_overlay(prompt: &str) -> Option<InferredTextOverlay> {
    if !suggests_text(prompt) {
        return None;
    }
    let content = extract_content(prompt)?;
    let lower = normalize(prompt);
    let start_time = extract_start_time(prompt, &lower).unwrap_or(0.0);
    let duration = extract_duration(&lower).unwrap_or(3.0);
    let position = extract_position(&lower);
    let font_size = extract_font_size(&lower).unwrap_or(24);
    let color = extract_color(prompt).unwrap_or_else(|| "#FFFFFF".into());

    Some(InferredTextOverlay {
        content,
        start_time,
        duration,
        position,
        font_size,
        color,
    })
}

fn extract_content(prompt: &str) -> Option<String> {
    if let Some(q) = extract_quoted(prompt) {
        return Some(q);
    }

    let lower = normalize(prompt);
    for marker in [
        "escrito ",
        "escreva ",
        "escrever ",
        "dizendo ",
        "saying ",
        "caption ",
        "subtitle ",
        "legenda ",
        "texto ",
        "text ",
    ] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            // "texto escrito …" — skip to the more specific marker
            if marker == "texto " && after.starts_with("escrito ") {
                continue;
            }
            if marker == "text " && after.starts_with("written ") {
                continue;
            }
            let content_lower = take_content_token(after)?;
            if content_lower.eq_ignore_ascii_case("um")
                || content_lower.eq_ignore_ascii_case("uma")
                || content_lower.eq_ignore_ascii_case("the")
                || content_lower.eq_ignore_ascii_case("a")
            {
                continue;
            }
            return Some(
                original_casing(prompt, &lower, idx + marker.len(), content_lower)
                    .unwrap_or_else(|| content_lower.to_string()),
            );
        }
    }
    None
}

fn original_casing(
    prompt: &str,
    lower: &str,
    lower_start: usize,
    content_lower: &str,
) -> Option<String> {
    let char_start = lower[..lower_start].chars().count();
    let char_len = content_lower.chars().count();
    let sliced: String = prompt
        .chars()
        .skip(char_start)
        .take(char_len)
        .collect();
    if sliced.is_empty() {
        None
    } else {
        Some(sliced)
    }
}

fn take_content_token(after_lower: &str) -> Option<&str> {
    let mut t = after_lower.trim_start();
    for art in ["um ", "uma ", "o ", "a ", "the ", "an "] {
        if let Some(r) = t.strip_prefix(art) {
            t = r;
            break;
        }
    }
    let stops = [
        " em ",
        " no ",
        " na ",
        " at ",
        " com ",
        " for ",
        " durante ",
        " na parte",
        " no canto",
        " with ",
        ",",
        ";",
        ". ",
    ];
    let mut end = t.len();
    for stop in stops {
        if let Some(i) = t.find(stop) {
            end = end.min(i);
        }
    }
    let slice = t[..end].trim();
    if slice.is_empty() {
        None
    } else {
        Some(slice)
    }
}

fn extract_start_time(prompt: &str, lower: &str) -> Option<f64> {
    for marker in [" em ", " at ", " no minuto ", " no ", " as "] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if let Some(t) = parse_leading_timestamp(after.trim_start()) {
                // Prefer mm:ss / values that look like timeline points
                return Some(t);
            }
        }
    }
    // First mm:ss in the prompt
    extract_timestamps(prompt)
        .into_iter()
        .find(|t| *t >= 60.0 || prompt.contains(':'))
        .or_else(|| extract_timestamps(prompt).into_iter().next())
}

fn extract_duration(lower: &str) -> Option<f64> {
    for marker in [
        "duracao de ",
        "duration of ",
        "duration ",
        "durante ",
        " for ",
        "por ",
        "com ",
    ] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if let Some(d) = parse_number_with_seconds(after) {
                return Some(d);
            }
        }
    }
    // "5 segundos de duracao" / "5 seconds duration"
    let mut search = lower;
    while let Some(rel) = search.find(|c: char| c.is_ascii_digit()) {
        let at = &search[rel..];
        if let Some(d) = parse_number_with_seconds(at) {
            // Prefer when followed by duration cue nearby
            let window = &at[..at.len().min(40)];
            if window.contains("duracao")
                || window.contains("duration")
                || window.contains("segundo")
                || window.contains("second")
            {
                return Some(d);
            }
        }
        search = &search[rel + 1..];
    }
    None
}

fn parse_number_with_seconds(text: &str) -> Option<f64> {
    let (num, rest) = take_leading_number(text)?;
    let rest = rest.trim_start();
    if rest.starts_with("segundo")
        || rest.starts_with("second")
        || rest.starts_with("seg ")
        || (rest.starts_with('s')
            && rest
                .chars()
                .nth(1)
                .is_none_or(|c| c.is_whitespace() || matches!(c, '.' | ',' | '!')))
    {
        return Some(num);
    }
    None
}

fn extract_position(lower: &str) -> String {
    if lower.contains("debaixo")
        || lower.contains("inferior")
        || lower.contains("bottom")
        || lower.contains("embaixo")
    {
        return "bottom_center".into();
    }
    if lower.contains("cima")
        || lower.contains("topo")
        || lower.contains("superior")
        || lower.contains("top")
    {
        return "top_center".into();
    }
    if lower.contains("centro") || lower.contains("meio") || lower.contains("center") || lower.contains("middle")
    {
        return "center".into();
    }
    "bottom_center".into()
}

fn extract_font_size(lower: &str) -> Option<u32> {
    for marker in [
        "tamanho da fonte ",
        "tamanho de fonte ",
        "fonte ",
        "font size ",
        "fontsize ",
        "font_size ",
        "font ",
    ] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if let Some((n, _)) = take_leading_number(after) {
                if n >= 8.0 && n <= 200.0 {
                    return Some(n as u32);
                }
            }
        }
    }
    None
}

fn extract_color(prompt: &str) -> Option<String> {
    let lower = prompt.to_lowercase();
    let idx = lower.find('#')?;
    let hex: String = lower[idx + 1..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    if hex.is_empty() {
        return None;
    }
    let normalized = match hex.len() {
        3 => hex
            .chars()
            .flat_map(|c| [c, c])
            .collect::<String>(),
        5 => format!("{hex}0"), // #00000 → #000000
        6 | 8 => hex,
        _ if hex.len() > 8 => hex[..8].to_string(),
        _ => return None,
    };
    Some(format!("#{normalized}"))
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
    let push = |current: &mut String, times: &mut Vec<f64>| {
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
            push(&mut current, &mut times);
        }
    }
    push(&mut current, &mut times);
    times
}

fn parse_leading_timestamp(text: &str) -> Option<f64> {
    let t = text.trim_start();
    let mut token = String::new();
    for ch in t.chars() {
        if ch.is_ascii_digit() || ch == ':' || ch == '.' {
            token.push(ch);
        } else {
            break;
        }
    }
    if token.is_empty() {
        return None;
    }
    parse_timestamp(&token)
}

fn parse_timestamp(raw: &str) -> Option<f64> {
    let s = raw.trim().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    if !s.contains(':') {
        return s.parse::<f64>().ok();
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

fn take_leading_number(text: &str) -> Option<(f64, &str)> {
    let t = text.trim_start();
    let mut end = 0usize;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (i, ch) in t.char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            end = i + ch.len_utf8();
        } else if (ch == '.' || ch == ',') && !seen_dot && seen_digit {
            seen_dot = true;
            end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    if t[end..].starts_with(':') {
        return None;
    }
    let num: f64 = t[..end].replace(',', ".").parse().ok()?;
    Some((num, &t[end..]))
}

fn normalize(prompt: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_dia_unquoted_pt() {
        let prompt = "Insira um texto escrito Bom dia em 2:30 com 5 segundos de duração, na parte debaixo da tela, com o tamanho da fonte 22 e cor #00000";
        let t = infer_text_overlay(prompt).expect("overlay");
        assert_eq!(t.content, "Bom dia");
        assert_eq!(t.start_time, 150.0);
        assert_eq!(t.duration, 5.0);
        assert_eq!(t.position, "bottom_center");
        assert_eq!(t.font_size, 22);
        assert_eq!(t.color, "#000000");
    }

    #[test]
    fn quoted_en() {
        let t = infer_text_overlay(
            "add the text \"Hello\" at 10 seconds for 3 seconds at the bottom, font size 20, color #FF0000",
        )
        .unwrap();
        assert_eq!(t.content, "Hello");
        assert_eq!(t.start_time, 10.0);
        assert_eq!(t.duration, 3.0);
        assert_eq!(t.position, "bottom_center");
        assert_eq!(t.font_size, 20);
        assert_eq!(t.color, "#ff0000");
    }
}
