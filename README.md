# Ninja Editor

Editor de vídeo desktop (Tauri 2 + React + Rust) com planejamento de edições via prompts e IA local (Ollama).

## Status do MVP

Hoje o app gera um **contrato JSON** (`cut`, `concat`, `text_overlay`) a partir de linguagem natural. A execução com FFmpeg ainda não está ligada.

## Documentação

- [Funções do editor até o momento](docs/FUNCOES.md) — API Tauri, módulo Ollama, contrato JSON, UI e setup do sidecar.

## Como rodar

```bash
npm run tauri:dev
```

Na primeira vez o script prepara o sidecar do Ollama (se necessário) e o app pode baixar o modelo `qwen2.5:0.5b`.

## Stack

- Frontend: React + Vite + TypeScript
- Desktop: Tauri 2
- Backend: Rust
- IA: Ollama (`qwen2.5:0.5b`) como sidecar
