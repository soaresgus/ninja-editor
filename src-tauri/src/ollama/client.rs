use crate::ollama::{OLLAMA_BASE_URL, OLLAMA_HOST};
use serde_json::json;
use std::time::Duration;

pub async fn is_healthy() -> bool {
    let url = format!("{OLLAMA_BASE_URL}/api/tags");
    match reqwest::Client::new()
        .get(&url)
        .timeout(Duration::from_secs(2))
        .send()
        .await
    {
        Ok(res) => res.status().is_success(),
        Err(_) => false,
    }
}

pub async fn wait_until_healthy(attempts: u32, delay_ms: u64) -> Result<(), String> {
    for _ in 0..attempts {
        if is_healthy().await {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
    }
    Err(format!(
        "Ollama não respondeu em {OLLAMA_HOST} após {attempts} tentativas"
    ))
}

pub async fn ensure_model(model: &str) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60 * 30))
        .build()
        .map_err(|e| e.to_string())?;

    let tags = client
        .get(format!("{OLLAMA_BASE_URL}/api/tags"))
        .send()
        .await
        .map_err(|e| format!("Falha ao listar modelos: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Falha ao listar modelos: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("Resposta inválida de /api/tags: {e}"))?;

    let already = tags["models"]
        .as_array()
        .map(|models| {
            models.iter().any(|m| {
                m["name"]
                    .as_str()
                    .is_some_and(|name| name == model || name.starts_with(&format!("{model}:")))
            })
        })
        .unwrap_or(false);

    if already {
        return Ok(());
    }

    eprintln!("[ollama] baixando modelo {model}…");

    let res = client
        .post(format!("{OLLAMA_BASE_URL}/api/pull"))
        .json(&json!({ "name": model, "stream": false }))
        .send()
        .await
        .map_err(|e| format!("Falha no pull de {model}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Pull de {model} rejeitado: {e}"))?;

    let body = res
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("Resposta inválida do pull: {e}"))?;

    if let Some(err) = body.get("error").and_then(|v| v.as_str()) {
        return Err(format!("Pull de {model} falhou: {err}"));
    }

    Ok(())
}

pub async fn chat_json_schema(
    model: &str,
    system: &str,
    user: &str,
    format: serde_json::Value,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let body = json!({
        "model": model,
        "stream": false,
        "format": format,
        "options": {
            "temperature": 0.0,
            "num_predict": 512
        },
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });

    let res = client
        .post(format!("{OLLAMA_BASE_URL}/api/chat"))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Falha na chamada /api/chat: {e}"))?
        .error_for_status()
        .map_err(|e| format!("/api/chat rejeitou a requisição: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("Resposta inválida de /api/chat: {e}"))?;

    if let Some(err) = res.get("error").and_then(|v| v.as_str()) {
        return Err(format!("Ollama retornou erro: {err}"));
    }

    res["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "Resposta do Ollama sem message.content".into())
}
