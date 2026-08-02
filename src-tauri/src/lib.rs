mod ollama;

use ollama::{OllamaState, OllamaStatus, SharedOllamaState, MODEL, OLLAMA_BASE_URL};
use ollama::plan::EditPlan;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
async fn ollama_status(state: State<'_, SharedOllamaState>) -> Result<OllamaStatus, String> {
    let ready = *state.ready.lock().await;
    Ok(OllamaStatus {
        ready,
        model: MODEL.to_string(),
        base_url: OLLAMA_BASE_URL.to_string(),
    })
}

#[tauri::command]
async fn ensure_ollama_ready(
    app: AppHandle,
    state: State<'_, SharedOllamaState>,
) -> Result<OllamaStatus, String> {
    ollama::bootstrap(app, state.inner().clone()).await?;
    Ok(OllamaStatus {
        ready: true,
        model: MODEL.to_string(),
        base_url: OLLAMA_BASE_URL.to_string(),
    })
}

#[tauri::command]
async fn plan_edit(
    app: AppHandle,
    state: State<'_, SharedOllamaState>,
    prompt: String,
    source_video: String,
) -> Result<EditPlan, String> {
    if prompt.trim().is_empty() {
        return Err("prompt não pode ser vazio".into());
    }
    if source_video.trim().is_empty() {
        return Err("source_video não pode ser vazio".into());
    }

    if !*state.ready.lock().await {
        ollama::bootstrap(app, state.inner().clone()).await?;
    }

    ollama::plan::plan_edit(prompt, source_video).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let ollama_state: SharedOllamaState = Arc::new(OllamaState::default());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .manage(ollama_state.clone())
        .invoke_handler(tauri::generate_handler![
            ollama_status,
            ensure_ollama_ready,
            plan_edit
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let state = ollama_state.clone();

            tauri::async_runtime::spawn(async move {
                let _ = handle.emit("ollama://bootstrap-start", ());
                match ollama::bootstrap(handle.clone(), state).await {
                    Ok(()) => {
                        let _ = handle.emit(
                            "ollama://ready",
                            OllamaStatus {
                                ready: true,
                                model: MODEL.to_string(),
                                base_url: OLLAMA_BASE_URL.to_string(),
                            },
                        );
                    }
                    Err(err) => {
                        eprintln!("[ollama] bootstrap falhou: {err}");
                        let _ = handle.emit("ollama://error", err);
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
