use crate::ollama::{SharedOllamaState, OLLAMA_HOST, client};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_shell::ShellExt;
use tauri_plugin_shell::process::CommandEvent;

pub async fn ensure_running(app: &AppHandle, state: &SharedOllamaState) -> Result<(), String> {
    if client::is_healthy().await {
        eprintln!("[ollama] já está rodando em {OLLAMA_HOST}");
        return Ok(());
    }

    {
        let guard = state.child.lock().await;
        if guard.is_some() {
            drop(guard);
            return client::wait_until_healthy(40, 500).await;
        }
    }

    let models_dir = models_dir(app)?;
    fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Não foi possível criar OLLAMA_MODELS: {e}"))?;

    // Tauri copia `binaries/ollama-<triple>.exe` → `target/debug/ollama.exe`.
    // O ShellExt.sidecar() junta o nome ao diretório do exe atual, então o nome
    // correto em runtime é só "ollama" (sem o prefixo binaries/).
    ensure_native_libs_beside_exe()?;

    eprintln!(
        "[ollama] iniciando sidecar (OLLAMA_MODELS={})…",
        models_dir.display()
    );

    let cmd = app
        .shell()
        .sidecar("ollama")
        .map_err(|e| {
            format!(
                "Sidecar ollama não encontrado em target/debug. Rode `npm run setup:ollama` e reinicie o `tauri dev`. Detalhe: {e}"
            )
        })?
        .env("OLLAMA_HOST", OLLAMA_HOST)
        .env("OLLAMA_MODELS", models_dir.to_string_lossy().as_ref())
        .args(["serve"]);

    let (mut rx, child) = cmd
        .spawn()
        .map_err(|e| format!("Falha ao spawnar Ollama sidecar: {e}"))?;

    *state.child.lock().await = Some(child);

    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            match event {
                CommandEvent::Stdout(line) => {
                    eprintln!("[ollama] {}", String::from_utf8_lossy(&line));
                }
                CommandEvent::Stderr(line) => {
                    eprintln!("[ollama] {}", String::from_utf8_lossy(&line));
                }
                CommandEvent::Error(err) => {
                    eprintln!("[ollama] erro: {err}");
                }
                CommandEvent::Terminated(payload) => {
                    eprintln!("[ollama] encerrado: {payload:?}");
                }
                _ => {}
            }
        }
    });

    client::wait_until_healthy(60, 500).await
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|p| p.join("ollama-models"))
        .map_err(|e| format!("app_data_dir indisponível: {e}"))
}

/// Ollama procura `lib/ollama` ao lado do executável.
fn ensure_native_libs_beside_exe() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = exe
        .parent()
        .ok_or_else(|| "current_exe sem diretório pai".to_string())?;
    let dest_lib = exe_dir.join("lib");

    if dest_lib.join("ollama").exists() {
        return Ok(());
    }

    let src_lib = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join("lib");

    if !src_lib.exists() {
        eprintln!(
            "[ollama] aviso: libs nativas não encontradas em {} (GPU/CPU runners podem falhar)",
            src_lib.display()
        );
        return Ok(());
    }

    copy_dir_recursive(&src_lib, &dest_lib)
        .map_err(|e| format!("Falha ao copiar libs do Ollama para {}: {e}", dest_lib.display()))?;
    eprintln!("[ollama] libs nativas copiadas → {}", dest_lib.display());
    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if ty.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
