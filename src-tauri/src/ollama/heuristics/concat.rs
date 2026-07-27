//! Concat heuristic: join/merge intent + media paths from the prompt.
//!
//! Narrow safety net when the model invents filenames or intent detection
//! needs ≥2 real paths from the user text.

const MEDIA_EXTS: &[&str] = &[".mp4", ".mov", ".mkv", ".webm", ".avi", ".m4v"];

/// Infer a concat action when the prompt names ≥2 media files (and looks like a join,
/// or simply lists multiple files without a competing cut-only request).
pub fn infer_concat(prompt: &str) -> Option<Vec<String>> {
    let videos = extract_media_paths(prompt);
    if videos.len() < 2 {
        return None;
    }
    if suggests_concat_verb(prompt) || !looks_like_cut_only(prompt) {
        Some(videos)
    } else {
        None
    }
}

/// True when the prompt asks to join/merge, or names ≥2 media files without cut-only intent.
pub fn suggests_concat(prompt: &str) -> bool {
    if suggests_concat_verb(prompt) {
        return true;
    }
    extract_media_paths(prompt).len() >= 2 && !looks_like_cut_only(prompt)
}

pub fn extract_media_paths(prompt: &str) -> Vec<String> {
    let mut videos = Vec::new();
    let mut current = String::new();

    let flush = |current: &mut String, videos: &mut Vec<String>| {
        if current.is_empty() {
            return;
        }
        let cleaned = current.trim_matches(|c: char| {
            !c.is_alphanumeric()
                && c != '.'
                && c != '_'
                && c != '-'
                && c != '/'
                && c != '\\'
                && c != ':'
        });
        let lower = cleaned.to_lowercase();
        if MEDIA_EXTS.iter().any(|ext| lower.ends_with(ext)) && !videos.iter().any(|v| v == cleaned)
        {
            videos.push(cleaned.to_string());
        }
        current.clear();
    };

    for ch in prompt.chars() {
        if ch.is_whitespace() {
            flush(&mut current, &mut videos);
        } else {
            current.push(ch);
        }
    }
    flush(&mut current, &mut videos);
    videos
}

fn suggests_concat_verb(prompt: &str) -> bool {
    let lower = normalize(prompt);
    [
        "junt",
        "juntos",
        "concat",
        "unir",
        "uniao",
        "une ",
        "merge",
        "join ",
        "joining",
        "combine ",
        "stitch",
        "anexar",
        "anexa",
        "cola ",
        "colar ",
        "append",
        "sequencia",
        "um atras do outro",
        "um apos o outro",
        "one after another",
        "back to back",
        "fusionner",
        "zusammenfuegen",
        "zusammenfug",
    ]
    .iter()
    .any(|k| lower.contains(k))
}

fn looks_like_cut_only(prompt: &str) -> bool {
    let lower = normalize(prompt);
    let cutish = [
        "cort",
        "recort",
        "trim",
        "primeir",
        "trecho",
        " ate ",
        "cut ",
        "first ",
    ]
    .iter()
    .any(|k| lower.contains(k));
    cutish && !suggests_concat_verb(prompt)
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
    fn extracts_mixed_extensions() {
        assert_eq!(
            extract_media_paths("juntar abc.mp4 e xyz.mkv"),
            vec!["abc.mp4".to_string(), "xyz.mkv".to_string()]
        );
    }

    #[test]
    fn two_files_without_verb_still_concat() {
        assert_eq!(
            infer_concat("o video abc.mp4 e o xyz.mkv"),
            Some(vec!["abc.mp4".to_string(), "xyz.mkv".to_string()])
        );
        assert!(suggests_concat("abc.mp4 e xyz.mkv"));
    }

    #[test]
    fn cut_with_two_names_not_forced_to_concat() {
        assert_eq!(
            infer_concat("corte os primeiros 10s de abc.mp4 e ignore xyz.mkv"),
            None
        );
        assert!(!suggests_concat(
            "corte os primeiros 10s de abc.mp4 e ignore xyz.mkv"
        ));
    }

    #[test]
    fn join_verb_with_paths() {
        assert_eq!(
            infer_concat("join intro.mp4 and outro.mp4"),
            Some(vec!["intro.mp4".to_string(), "outro.mp4".to_string()])
        );
    }
}
