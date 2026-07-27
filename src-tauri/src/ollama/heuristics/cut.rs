//! Cut heuristic from natural-language prompts (PT/EN and common variants).
//!
//! Without total video duration (ffprobe), end-relative patterns
//! (e.g. "last 30s", "últimos 30s") are unsupported for now.

/// Try to infer `(start_time, end_time)` in seconds from the user text.
pub fn infer_cut(prompt: &str) -> Option<(f64, f64)> {
    let lower = normalize(prompt);
    if !looks_like_cut_intent(&lower) {
        return None;
    }

    // Structural: number+unit anywhere + prefix signal (e.g. "3 minutos iniciais").
    if let Some(range) = cut_prefix_duration(&lower) {
        return Some(range);
    }
    if let Some(range) = cut_first_n(&lower) {
        return Some(range);
    }
    if let Some(range) = cut_until_only(&lower) {
        return Some(range);
    }
    if let Some(range) = cut_from_for_duration(&lower) {
        return Some(range);
    }
    // "do minuto 3 até o 4" → 180..240 (minute clock indexes, not seconds).
    if let Some(range) = cut_minute_clock_range(&lower) {
        return Some(range);
    }
    if let Some(range) = cut_range(&lower) {
        return Some(range);
    }
    if let Some(range) = cut_from_start_duration(&lower) {
        return Some(range);
    }

    None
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
        .replace(',', ".")
}

fn looks_like_cut_intent(lower: &str) -> bool {
    const KEYS: &[&str] = &[
        "cort",
        "recort",
        "trecho",
        "pedaco",
        "primeir",
        "comec",
        "inici",
        "do minuto",
        "dos minutos",
        "segundo",
        "minuto",
        " de ",
        " ate ",
        "entre ",
        "ficar so",
        "fica so",
        "apenas ",
        "so os ",
        "so as ",
        "cut",
        "trim",
        "clip",
        "first ",
        "keep the first",
        "only the first",
        "from ",
        " until ",
        " between ",
        "starting at",
        "start at",
        "second",
        "minute",
        "iniciais",
        "inicial",
        "opening",
        "initial",
    ];
    KEYS.iter().any(|k| lower.contains(k))
}

/// Prefix trim when duration and a start-of-video cue appear in either order
/// (e.g. "3 minutos iniciais", "opening 3 minutes").
fn cut_prefix_duration(lower: &str) -> Option<(f64, f64)> {
    if is_remove_prefix_intent(lower) || is_end_relative(lower) || has_explicit_range(lower) {
        return None;
    }
    if !has_prefix_signal(lower) {
        return None;
    }
    let duration = find_any_numbered_duration(lower)?;
    if duration > 0.0 {
        Some((0.0, duration))
    } else {
        None
    }
}

fn has_prefix_signal(lower: &str) -> bool {
    const SIGNALS: &[&str] = &[
        "iniciais",
        "inicial",
        "inicio",
        "comeco",
        "primeir",
        "opening",
        "initial",
        "from the start",
        "from the beginning",
        "at the start",
        "at the beginning",
        "first ",
        "the first",
    ];
    SIGNALS.iter().any(|s| lower.contains(s))
}

fn is_end_relative(lower: &str) -> bool {
    const MARKERS: &[&str] = &[
        "ultimos",
        "ultimo",
        "ultimas",
        "ultima",
        "last ",
        "final seconds",
        "end of the video",
        "at the end",
        "from the end",
        "al final",
        "del final",
        "derniers",
        "derniere",
        "letzten",
        "letzte ",
        "am ende",
    ];
    MARKERS.iter().any(|m| lower.contains(m))
}

/// Scan for the first `N unit` duration (skips bare timestamps like 2:00).
fn find_any_numbered_duration(lower: &str) -> Option<f64> {
    let mut search = lower;
    while let Some(rel) = search.find(|c: char| c.is_ascii_digit()) {
        let at = &search[rel..];
        if let Some(dur) = parse_number_with_unit(at) {
            return Some(dur);
        }
        // Advance past this digit (or timestamp token) to avoid infinite loop.
        let advance = at
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ':')
            .map(|c| c.len_utf8())
            .sum::<usize>()
            .max(1);
        search = &search[rel + advance..];
    }
    None
}

fn cut_first_n(lower: &str) -> Option<(f64, f64)> {
    if is_remove_prefix_intent(lower) {
        return None;
    }

    let markers = [
        "primeiros",
        "primeiras",
        "primeiro",
        "primeira",
        "no comeco",
        "no inicio",
        "do comeco",
        "do inicio",
        "o comeco",
        "o inicio",
        "comeco",
        "inicio",
        "first ",
        "the first",
        "at the beginning",
        "at the start",
        "from the start",
        "from the beginning",
    ];

    for marker in markers {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if let Some(duration) = duration_after_first_marker(after) {
                if duration > 0.0 {
                    return Some((0.0, duration));
                }
            }
        }
    }

    if lower.contains("ficar com")
        || lower.contains("fica com")
        || lower.contains("ficar so")
        || lower.contains("fica so")
        || lower.contains("manter")
        || lower.contains("keep only")
        || lower.contains("keep the")
    {
        if lower.contains("comeco")
            || lower.contains("inicio")
            || lower.contains("primeir")
            || lower.contains("beginning")
            || lower.contains("start")
            || lower.contains("first")
        {
            if let Some(duration) = duration_after_first_marker(lower) {
                if duration > 0.0 {
                    return Some((0.0, duration));
                }
            }
        }
    }

    None
}

/// Duration right after "first"/"primeiro": "30 seconds", "2 minutes", or singular "minute".
fn duration_after_first_marker(after: &str) -> Option<f64> {
    parse_duration_expression(after)
        .or_else(|| {
            after
                .find(" de ")
                .and_then(|i| parse_duration_expression(&after[i + 4..]))
        })
        .or_else(|| {
            after
                .find(" of ")
                .and_then(|i| parse_duration_expression(&after[i + 4..]))
        })
        .or_else(|| parse_singular_unit_duration(after))
}

/// "primeiro minuto" / "first minute" → 60s (implicit count = 1).
fn parse_singular_unit_duration(text: &str) -> Option<f64> {
    let mut t = text.trim_start();
    for article in ["o ", "a ", "um ", "uma ", "the ", "an "] {
        if let Some(rest) = t.strip_prefix(article) {
            t = rest.trim_start();
            break;
        }
    }
    // bare "a minute" already stripped "a " above when present as article

    if t.starts_with("minutos") || t.starts_with("minutes") {
        // plural without a number is ambiguous — skip
        return None;
    }
    if t.starts_with("minuto") || t.starts_with("minute") || t.starts_with("min ") {
        return Some(60.0);
    }
    if t.starts_with("horas") || t.starts_with("hours") {
        return None;
    }
    if t.starts_with("hora") || t.starts_with("hour") {
        return Some(3600.0);
    }
    if t.starts_with("segundos") || t.starts_with("seconds") {
        return None;
    }
    if t.starts_with("segundo") || t.starts_with("second") {
        return Some(1.0);
    }
    None
}

fn is_remove_prefix_intent(lower: &str) -> bool {
    const REMOVE: &[&str] = &[
        "remova os primeiros",
        "remover os primeiros",
        "remove os primeiros",
        "tire os primeiros",
        "tirar os primeiros",
        "pule os primeiros",
        "pular os primeiros",
        "descarte os primeiros",
        "descartar os primeiros",
        "corte fora os primeiros",
        "corta fora os primeiros",
        "sem os primeiros",
        "remove the first",
        "drop the first",
        "skip the first",
        "strip the first",
        "without the first",
    ];
    REMOVE.iter().any(|k| lower.contains(k))
}

fn cut_until_only(lower: &str) -> Option<(f64, f64)> {
    if has_explicit_range(lower) {
        return None;
    }

    let markers = [
        " ate os ",
        " ate o ",
        " ate a ",
        " ate ",
        " until ",
        " up to ",
        " till ",
    ];
    for marker in markers {
        if let Some(idx) = lower.find(marker) {
            // Timestamp/number before "até" means a real range, not "from 0 until".
            if has_timestamp_or_number_before(&lower[..idx]) {
                continue;
            }
            let after = &lower[idx + marker.len()..];
            if after.trim_start().starts_with("final")
                || after.trim_start().starts_with("fim")
                || after.trim_start().starts_with("end")
            {
                continue;
            }
            if let Some(end) = parse_time_or_duration(after) {
                if end > 0.0 {
                    return Some((0.0, end));
                }
            }
        }
    }
    None
}

fn has_timestamp_or_number_before(before: &str) -> bool {
    before.chars().any(|c| c.is_ascii_digit())
}

fn cut_from_for_duration(lower: &str) -> Option<(f64, f64)> {
    let start_markers = [
        "a partir de ",
        "a partir dos ",
        "a partir das ",
        "desde ",
        "comecando em ",
        "comecando no ",
        "starting at ",
        "starting from ",
        "start at ",
        "from ",
    ];
    for marker in start_markers {
        if let Some(idx) = lower.find(marker) {
            let after_start = &lower[idx + marker.len()..];
            let start = parse_time_or_duration(after_start)?;
            for dur_marker in [
                " por ",
                " durante ",
                " com duracao de ",
                " duracao de ",
                " for ",
                " lasting ",
                " duration ",
            ] {
                if let Some(d_idx) = after_start.find(dur_marker) {
                    let after_dur = &after_start[d_idx + dur_marker.len()..];
                    if let Some(duration) = parse_duration_expression(after_dur) {
                        let end = start + duration;
                        if end > start {
                            return Some((start, end));
                        }
                    }
                }
            }
        }
    }
    None
}

/// "do minuto 3 até o 4" / "from minute 3 to 4" → seconds (180..240).
/// Bare integers after minute/minuto are clock indexes, not seconds.
/// mm:ss forms (minuto 2:00) are left to [`cut_range`].
fn cut_minute_clock_range(lower: &str) -> Option<(f64, f64)> {
    const START_MARKERS: &[&str] = &["minuto ", "minutos ", "minute ", "minutes "];
    const END_MARKERS: &[&str] = &[
        " ate os ",
        " ate o ",
        " ate a ",
        " ate ",
        " ao minuto ",
        " ao ",
        " to minute ",
        " to ",
        " until ",
        " till ",
    ];

    for sm in START_MARKERS {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(sm) {
            let idx = search_from + rel;
            let after = &lower[idx + sm.len()..];
            let Some((start_idx, rest_after_start)) = take_leading_number(after) else {
                search_from = idx + sm.len();
                continue;
            };
            // mm:ss already encodes seconds — defer to cut_range.
            if rest_after_start.trim_start().starts_with(':') {
                search_from = idx + sm.len();
                continue;
            }

            let start = start_idx * 60.0;
            for em in END_MARKERS {
                if let Some(e_idx) = after.find(em) {
                    let mut end_part = after[e_idx + em.len()..].trim_start();
                    for art in [
                        "minuto ",
                        "minutos ",
                        "minute ",
                        "minutes ",
                        "o ",
                        "a ",
                        "os ",
                        "as ",
                        "the ",
                    ] {
                        if let Some(r) = end_part.strip_prefix(art) {
                            end_part = r.trim_start();
                            break;
                        }
                    }
                    // Explicit seconds on the end: "até 4 segundos".
                    if let Some(end_secs) = parse_number_with_unit(end_part) {
                        if end_part.contains("segundo") || end_part.contains("second") {
                            if end_secs > start {
                                return Some((start, end_secs));
                            }
                            break;
                        }
                    }
                    let Some((end_idx, end_rest)) = take_leading_number(end_part) else {
                        continue;
                    };
                    if end_rest.trim_start().starts_with(':') {
                        if let Some(end_ts) = parse_leading_timestamp(end_part) {
                            if end_ts > start {
                                return Some((start, end_ts));
                            }
                        }
                        continue;
                    }
                    let end = end_idx * 60.0;
                    if end > start {
                        return Some((start, end));
                    }
                }
            }
            search_from = idx + sm.len();
        }
    }
    None
}

fn cut_range(lower: &str) -> Option<(f64, f64)> {
    for between in ["entre ", "between "] {
        if let Some(idx) = lower.find(between) {
            let after = &lower[idx + between.len()..];
            let times = extract_timestamps(after);
            if times.len() >= 2 && times[1] > times[0] {
                return Some((times[0], times[1]));
            }
        }
    }

    let start_markers = [
        " de ", " do ", " da ", " dos ", " das ", " em ", " from ", " at ",
    ];
    for sm in start_markers {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(sm) {
            let idx = search_from + rel;
            let after_start = &lower[idx + sm.len()..];
            let start = match parse_time_or_duration(after_start) {
                Some(s) => s,
                None => {
                    search_from = idx + sm.len();
                    continue;
                }
            };

            let end_part = after_start;
            let end = [
                " ate ",
                " ate o ",
                " ate a ",
                " ate os ",
                " ao ",
                " to ",
                " until ",
                " till ",
            ]
            .iter()
            .find_map(|marker| {
                end_part.find(marker).and_then(|e_idx| {
                    let after_end = &end_part[e_idx..];
                    let skipped = after_end
                        .strip_prefix(" ate os ")
                        .or_else(|| after_end.strip_prefix(" ate o "))
                        .or_else(|| after_end.strip_prefix(" ate a "))
                        .or_else(|| after_end.strip_prefix(" ate "))
                        .or_else(|| after_end.strip_prefix(" ao "))
                        .or_else(|| after_end.strip_prefix(" until "))
                        .or_else(|| after_end.strip_prefix(" till "))
                        .or_else(|| after_end.strip_prefix(" to "))
                        .unwrap_or(after_end);
                    parse_time_or_duration(skipped)
                })
            });

            if let Some(end_time) = end {
                if end_time > start {
                    return Some((start, end_time));
                }
            }
            search_from = idx + sm.len();
        }
    }

    let times = extract_timestamps(lower);
    if times.len() >= 2 && times[1] > times[0] {
        // Bare integers next to "minuto N … M" are clock indexes, not seconds.
        if is_minute_clock_index_prompt(lower) && !times.iter().any(|t| (*t - t.floor()).abs() > 1e-9) {
            let start = times[0] * 60.0;
            let end = times[1] * 60.0;
            if end > start {
                return Some((start, end));
            }
        }
        return Some((times[0], times[1]));
    }

    None
}

fn is_minute_clock_index_prompt(lower: &str) -> bool {
    for marker in ["minuto ", "minute "] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if let Some((n, rest)) = take_leading_number(after) {
                if rest.trim_start().starts_with(':') {
                    continue;
                }
                if n >= 0.0 {
                    return true;
                }
            }
        }
    }
    false
}

fn cut_from_start_duration(lower: &str) -> Option<(f64, f64)> {
    if has_explicit_range(lower)
        || lower.contains("a partir")
        || lower.contains("desde ")
        || lower.contains("starting at")
        || lower.contains("starting from")
    {
        return None;
    }
    if lower.contains("ultim") || lower.contains("last ") {
        return None;
    }

    for marker in [
        "corte de ",
        "cortar de ",
        "corta de ",
        "trecho de ",
        "clip de ",
        "clipe de ",
        "cut of ",
        "trim of ",
        "clip of ",
        "keep ",
    ] {
        if let Some(idx) = lower.find(marker) {
            let after = &lower[idx + marker.len()..];
            if has_range_continuation(after) {
                continue;
            }
            if let Some(duration) = parse_duration_expression(after) {
                if duration > 0.0 {
                    return Some((0.0, duration));
                }
            }
        }
    }

    None
}

fn has_explicit_range(lower: &str) -> bool {
    let has_from = lower.contains(" de ")
        || lower.contains(" do ")
        || lower.contains(" da ")
        || lower.contains(" em ")
        || lower.contains("entre ")
        || lower.contains(" from ")
        || lower.contains(" at ")
        || lower.contains("between ");
    let has_to = lower.contains(" ate ")
        || lower.contains(" ao ")
        || lower.contains(" to ")
        || lower.contains(" until ");
    (has_from && has_to) || lower.contains("entre ") || lower.contains("between ")
}

fn has_range_continuation(after: &str) -> bool {
    after.contains(" ate ")
        || after.contains(" ao ")
        || after.contains(" to ")
        || after.contains(" until ")
}

fn parse_duration_expression(text: &str) -> Option<f64> {
    let t = text.trim_start();
    if let Some(secs) = parse_number_with_unit(t) {
        return Some(secs);
    }
    parse_leading_timestamp(t)
}

fn parse_time_or_duration(text: &str) -> Option<f64> {
    let t = text.trim_start();
    // "minuto N" / "minute N" = clock index → N*60. "minuto 2:00" stays mm:ss seconds.
    for (prefix, scale) in [
        ("minuto ", 60.0),
        ("minutos ", 60.0),
        ("minute ", 60.0),
        ("minutes ", 60.0),
        ("hora ", 3600.0),
        ("horas ", 3600.0),
        ("hour ", 3600.0),
        ("hours ", 3600.0),
        ("segundo ", 1.0),
        ("segundos ", 1.0),
        ("second ", 1.0),
        ("seconds ", 1.0),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            let rest = rest.trim_start();
            if rest.chars().any(|c| c == ':') {
                return parse_leading_timestamp(rest);
            }
            if let Some((n, _)) = take_leading_number(rest) {
                return Some(n * scale);
            }
            return parse_duration_expression(rest);
        }
    }
    parse_duration_expression(t)
}

fn parse_number_with_unit(text: &str) -> Option<f64> {
    let (num, rest) = take_leading_number(text)?;
    let rest = rest.trim_start();

    if rest.starts_with("segundo")
        || rest.starts_with("seg ")
        || rest.starts_with("segs")
        || rest.starts_with("second")
        || (rest.starts_with('s')
            && rest
                .chars()
                .nth(1)
                .is_none_or(|c| c.is_whitespace() || matches!(c, '.' | '!' | '?' | ')')))
    {
        return Some(num);
    }
    if rest.starts_with("minuto")
        || rest.starts_with("min ")
        || rest.starts_with("mins")
        || rest.starts_with("minute")
    {
        let mut total = num * 60.0;
        if let Some(e_idx) = rest.find(" e ").or_else(|| rest.find(" and ")) {
            let skip = if rest[e_idx..].starts_with(" and ") {
                5
            } else {
                3
            };
            if let Some(extra) = parse_number_with_unit(&rest[e_idx + skip..]) {
                total += extra;
            }
        }
        return Some(total);
    }
    if rest.starts_with("hora") || rest.starts_with("hr") || rest.starts_with("hour") {
        let mut total = num * 3600.0;
        if let Some(e_idx) = rest.find(" e ").or_else(|| rest.find(" and ")) {
            let skip = if rest[e_idx..].starts_with(" and ") {
                5
            } else {
                3
            };
            if let Some(extra) = parse_number_with_unit(&rest[e_idx + skip..]) {
                total += extra;
            }
        }
        return Some(total);
    }
    None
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
    let num_str = t[..end].replace(',', ".");
    let num: f64 = num_str.parse().ok()?;
    Some((num, &t[end..]))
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
        if ch.is_ascii_digit() || ch == ':' || ch == '.' {
            current.push(ch);
        } else {
            push_current(&mut current, &mut times);
        }
    }
    push_current(&mut current, &mut times);
    times
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_n_seconds() {
        assert_eq!(
            infer_cut("corte os primeiros 30 segundos do vídeo"),
            Some((0.0, 30.0))
        );
        assert_eq!(infer_cut("Corta os primeiros 30s"), Some((0.0, 30.0)));
        assert_eq!(
            infer_cut("quero apenas os primeiros 2 minutos"),
            Some((0.0, 120.0))
        );
        assert_eq!(
            infer_cut("fica só com o começo de 45 segundos"),
            Some((0.0, 45.0))
        );
        assert_eq!(
            infer_cut("cut the first 25 seconds"),
            Some((0.0, 25.0))
        );
        assert_eq!(infer_cut("corte o primeiro minuto"), Some((0.0, 60.0)));
        assert_eq!(infer_cut("cut the first minute"), Some((0.0, 60.0)));
        assert_eq!(
            infer_cut("quero só o primeiro minuto do vídeo"),
            Some((0.0, 60.0))
        );
    }

    #[test]
    fn prefix_duration_either_order() {
        assert_eq!(
            infer_cut("corte os 3 minutos iniciais"),
            Some((0.0, 180.0))
        );
        assert_eq!(
            infer_cut("cut the opening 3 minutes"),
            Some((0.0, 180.0))
        );
        assert_eq!(
            infer_cut("keep the initial 3 minutes"),
            Some((0.0, 180.0))
        );
        assert_eq!(
            infer_cut("quero os 2 minutos do inicio"),
            Some((0.0, 120.0))
        );
    }

    #[test]
    fn explicit_range_not_forced_to_prefix() {
        assert_eq!(
            infer_cut("corte de 1:00 até 2:00"),
            Some((60.0, 120.0))
        );
        assert_eq!(
            infer_cut("Faça um corte do minuto 2:00 até 2:30"),
            Some((120.0, 150.0))
        );
    }

    #[test]
    fn minute_clock_indexes_to_seconds() {
        assert_eq!(
            infer_cut("corte do minuto 3 até o 4"),
            Some((180.0, 240.0))
        );
        assert_eq!(
            infer_cut("cut from minute 3 to minute 4"),
            Some((180.0, 240.0))
        );
        assert_eq!(
            infer_cut("corte do minuto 2 até o 5"),
            Some((120.0, 300.0))
        );
        assert_eq!(
            infer_cut("corte do minuto 2 ao 4"),
            Some((120.0, 240.0))
        );
        assert_eq!(
            infer_cut("cut from minute 2 to 4"),
            Some((120.0, 240.0))
        );
    }

    #[test]
    fn range_mm_ss() {
        assert_eq!(
            infer_cut("Faça um corte do minuto 2:00 até 2:30"),
            Some((120.0, 150.0))
        );
        assert_eq!(
            infer_cut("corta de 5 segundos até 18.5"),
            Some((5.0, 18.5))
        );
        assert_eq!(infer_cut("entre 10 e 40 segundos"), Some((10.0, 40.0)));
        assert_eq!(infer_cut("cut from 2:00 to 2:30"), Some((120.0, 150.0)));
        assert_eq!(
            infer_cut("between 10 and 40 seconds"),
            Some((10.0, 40.0))
        );
        assert_eq!(
            infer_cut("corte em 2:50 até 2:55"),
            Some((170.0, 175.0))
        );
        assert_eq!(
            infer_cut("cut at 2:50 until 2:55"),
            Some((170.0, 175.0))
        );
    }

    #[test]
    fn until_only() {
        assert_eq!(infer_cut("corte até 30 segundos"), Some((0.0, 30.0)));
        assert_eq!(infer_cut("corta até 2:30"), Some((0.0, 150.0)));
        assert_eq!(infer_cut("cut until 30 seconds"), Some((0.0, 30.0)));
    }

    #[test]
    fn from_for_duration() {
        assert_eq!(
            infer_cut("a partir de 1:00 por 30 segundos"),
            Some((60.0, 90.0))
        );
        assert_eq!(
            infer_cut("starting at 1:00 for 30 seconds"),
            Some((60.0, 90.0))
        );
    }

    #[test]
    fn remove_first_n_not_supported_without_duration() {
        assert_eq!(infer_cut("remova os primeiros 30 segundos"), None);
        assert_eq!(infer_cut("remove the first 30 seconds"), None);
    }
}
