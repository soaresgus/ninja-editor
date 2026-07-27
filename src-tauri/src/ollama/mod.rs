pub mod client;
pub mod heuristics;
pub mod plan;
pub mod sidecar;

pub const MODEL: &str = "qwen2.5:0.5b";
pub const OLLAMA_HOST: &str = "127.0.0.1:11434";
pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";

use serde::Serialize;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::sync::Mutex;

#[derive(Default)]
pub struct OllamaState {
    pub child: Mutex<Option<tauri_plugin_shell::process::CommandChild>>,
    pub ready: Mutex<bool>,
}

#[derive(Debug, Serialize, Clone)]
pub struct OllamaStatus {
    pub ready: bool,
    pub model: String,
    pub base_url: String,
}

pub type SharedOllamaState = Arc<OllamaState>;

pub async fn bootstrap(app: AppHandle, state: SharedOllamaState) -> Result<(), String> {
    sidecar::ensure_running(&app, &state).await?;
    client::ensure_model(MODEL).await?;
    *state.ready.lock().await = true;
    Ok(())
}
