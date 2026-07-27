# Ninja Editor — Documentação das funções (MVP)

Documentação do que o editor faz **até o momento**. Escopo atual: transformar prompts humanizados em um **contrato JSON** de edição. A execução via FFmpeg ainda **não** está implementada.

## Visão geral

```
React (prompt + vídeo)
    → invoke Tauri
        → Ollama (sidecar qwen2.5:0.5b)
            → contrato JSON (cut | concat | text_overlay)
                → [futuro] FFmpeg no Rust
```

| Camada | Stack |
|--------|--------|
| Frontend | React 19 + Vite + TypeScript |
| Shell desktop | Tauri 2 |
| Backend | Rust |
| IA local | Ollama (`qwen2.5:0.5b`) como sidecar |
| Edição de mídia | Planejada (FFmpeg) — pendente |

---

## Como rodar

```bash
npm run setup:ollama   # prepara o binário sidecar (uma vez / quando faltar)
npm run tauri:dev      # setup + tauri dev
```

Scripts úteis em `package.json`:

| Script | Função |
|--------|--------|
| `setup:ollama` | Baixa/copia o binário Ollama para `src-tauri/binaries/` |
| `tauri:dev` | Setup do sidecar + sobe o app em modo desenvolvimento |
| `tauri:build` | Setup do sidecar + build de distribuição |

---

## Comandos Tauri (API para o frontend)

Expostos em `src-tauri/src/lib.rs` via `invoke`.

### `ollama_status`

Retorna o estado atual do runtime de IA.

**Retorno (`OllamaStatus`):**

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `ready` | `boolean` | `true` se sidecar + modelo estão prontos |
| `model` | `string` | Modelo em uso (`qwen2.5:0.5b`) |
| `base_url` | `string` | URL da API local (`http://127.0.0.1:11434`) |

### `ensure_ollama_ready`

Força o bootstrap: sobe o sidecar (se necessário), faz pull do modelo e marca `ready`.

**Uso:** botão “Tentar de novo” na UI quando o bootstrap falha.

### `plan_edit`

Gera o contrato JSON de edição a partir de um prompt.

**Parâmetros:**

| Nome | Tipo | Obrigatório | Descrição |
|------|------|-------------|-----------|
| `prompt` | `string` | sim | Pedido em linguagem natural (**qualquer idioma**) |
| `sourceVideo` | `string` | sim | Caminho do vídeo principal (camelCase no JS) |

**Retorno:** `EditPlan` (ver [Contrato JSON](#contrato-json-editplan)).

**Comportamento:**

1. Valida prompt e `source_video` não vazios.
2. Se o pedido for “últimos N / final N” e não houver duração do vídeo → **erro claro** (MVP ainda sem ffprobe).
3. Se Ollama ainda não estiver pronto, executa `bootstrap`.
4. Chama o modelo com **JSON Schema `oneOf`** (Ollama-first).
5. Valida o plano; se inválido → **1 retry** com feedback de validação.
6. Só se o JSON continuar irrecuperável → fallback heurístico mínimo.
7. Valida o plano final antes de devolver.

---

## Eventos emitidos pelo backend

Emitidos no `setup` do app (`src-tauri/src/lib.rs`):

| Evento | Payload | Quando |
|--------|---------|--------|
| `ollama://bootstrap-start` | — | Início do bootstrap automático |
| `ollama://ready` | `OllamaStatus` | Sidecar + modelo OK |
| `ollama://error` | `string` | Falha no bootstrap |

A UI em `src/App.tsx` escuta esses eventos para atualizar o status.

---

## Módulo Ollama (Rust)

Constantes em `src-tauri/src/ollama/mod.rs`:

| Constante | Valor |
|-----------|--------|
| `MODEL` | `qwen2.5:0.5b` |
| `OLLAMA_HOST` | `127.0.0.1:11434` |
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` |

### `bootstrap`

Orquestra:

1. `sidecar::ensure_running` — sobe `ollama serve` se a API não estiver saudável.
2. `client::ensure_model` — faz `pull` do modelo se ainda não existir.
3. Marca `OllamaState.ready = true`.

### Sidecar — `sidecar::ensure_running`

Arquivo: `src-tauri/src/ollama/sidecar.rs`

| Responsabilidade | Detalhe |
|------------------|---------|
| Health check | Se `/api/tags` já responde, não sobe outro processo |
| Spawn | `shell().sidecar("ollama").args(["serve"])` |
| Modelos isolados | `OLLAMA_MODELS` em `%AppData%/me.soaresgus.ninja-editor/ollama-models` |
| Libs nativas | Copia `binaries/lib` para ao lado do `exe` em `target/debug` (Ollama espera `lib/ollama`) |

**Nota:** em runtime o nome do sidecar é `ollama` (Tauri copia `binaries/ollama-<triple>.exe` → `target/debug/ollama.exe`). Em `externalBin` / capabilities o caminho de config continua `binaries/ollama`.

### Cliente HTTP — `client`

Arquivo: `src-tauri/src/ollama/client.rs`

| Função | Descrição |
|--------|-----------|
| `is_healthy` | `GET /api/tags` com timeout curto |
| `wait_until_healthy` | Polling até a API responder |
| `ensure_model` | Lista modelos; se faltar, `POST /api/pull` |
| `chat_json_schema_messages` | `POST /api/chat` com `format` = JSON Schema, histórico de mensagens (suporta retry), `temperature: 0` |

### Planejamento — `plan::plan_edit`

Arquivo: `src-tauri/src/ollama/plan.rs`

Fluxo **Ollama-first**:

1. **System prompt em inglês** (papel de compilador, regras de tempo, anti-alucinação, few-shots). Instrui o modelo a entender o pedido em **qualquer idioma**.
2. **User message em inglês** com contexto (`source_video`, `video_duration_seconds: null`) + o **pedido real** do usuário (PT, EN, ES, etc.).
3. Schema JSON com `actions.items.oneOf` tipado (`cut` | `concat` | `text_overlay`) — campos não podem se misturar.
4. Parse/validação do JSON do modelo; mensagens de erro de validação (usadas no retry) em **inglês**.
5. Plano válido do modelo **não** é sobrescrito por heurística.
6. Se inválido → 1 retry com erros de validação na conversa.
7. Heurísticas em `heuristics/` só como **rede curta / último recurso** (JSON irrecuperável) ou gaps pontuais (ex.: `cut` sem `end_time`) — **não** são o motor principal. Inclui padrão estrutural estreito (`número + unidade + sinal de prefixo`, ex. *“3 minutos iniciais”*) e concat por ≥2 paths de mídia no prompt (ex. *abc.mp4* + *xyz.mkv*), corrigindo nomes inventados pelo modelo.

**Limite conhecido (MVP):**

- Pedidos como *“corte os últimos 37 segundos”* / *“cut the last 37 seconds”* exigem duração do arquivo. Sem ffprobe, a API retorna: *“Cutting the last N seconds requires knowing the video duration (not available in this MVP yet).”*

**Reparos mínimos (não engessam o modelo):**

- `"actions": ["cut"]` → tenta completar com heurística de corte se o prompt tiver intervalo claro.
- `cut` com campos extras (`videos`) e sem `end_time` → tenta reparar; senão retry/erro.
- Pedido claro de cut + JSON com `concat`/`text_overlay` alucinados → reconcile remove o tipo errado e completa o cut quando possível.

---

## Contrato JSON (`EditPlan`)

Este é o contrato que o FFmpeg deverá interpretar no futuro.

```json
{
  "version": "1.0",
  "source_video": "caminho/para/video_input.mp4",
  "output_name": "video_editado.mp4",
  "settings": {
    "resolution": "1080p",
    "fps": 30
  },
  "actions": [
    {
      "type": "cut",
      "start_time": 120.0,
      "end_time": 150.0
    }
  ]
}
```

### Actions do MVP

#### `cut` — corte simples

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `type` | `"cut"` | Discriminador |
| `start_time` | `number` | Início em **segundos** |
| `end_time` | `number` | Fim em **segundos** (`>` start) |

Exemplo de prompt: *“Faça um corte do minuto 2:00 até 2:30”* ou *“cut from 2:00 to 2:30”* → `120`–`150`.

#### `concat` — juntar vídeos

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `type` | `"concat"` | Discriminador |
| `videos` | `string[]` | Lista com pelo menos 2 caminhos |

#### `text_overlay` — texto / legenda

| Campo | Tipo | Padrão | Descrição |
|-------|------|--------|-----------|
| `type` | `"text_overlay"` | — | Discriminador |
| `content` | `string` | — | Texto exibido |
| `start_time` | `number` | — | Início em segundos |
| `duration` | `number` | — | Duração em segundos (`>` 0) |
| `position` | `string` | `bottom_center` | Posição na tela |
| `font_size` | `number` | `24` | Tamanho da fonte |
| `color` | `string` | `#FFFFFF` | Cor |

---

## Frontend (`src/App.tsx`)

Funções da UI:

| Função | Papel |
|--------|--------|
| `setup` (em `useEffect`) | Lê `ollama_status` e escuta eventos de bootstrap |
| `retryBootstrap` | Chama `ensure_ollama_ready` |
| `generatePlan` | Chama `plan_edit` e exibe o JSON / erro |

Campos da tela:

- **Vídeo de origem** — caminho informado ao planejador.
- **Prompt** — linguagem natural (qualquer idioma; prompts internos do modelo são em inglês).
- **Gerar contrato JSON** — dispara `plan_edit`.
- **Status** — pill de booting / pronto / erro.

---

## Setup do sidecar

Script: `scripts/setup-ollama-sidecar.mjs`

Ordem de prioridade:

1. Sidecar já existe em `src-tauri/binaries/ollama-<target-triple>.exe`
2. Copia de instalação local (PATH / `LocalAppData/Programs/Ollama`)
3. Download do release GitHub (`ollama-windows-amd64.zip`, etc.) + extração

Também copia `lib/` (runners nativos) para `src-tauri/binaries/lib/`.

---

## O que ainda não existe

| Item | Status |
|------|--------|
| Execução FFmpeg a partir do contrato | Pendente |
| Duração do vídeo (ffprobe) para “últimos N” | Pendente |
| Seletor de arquivo de vídeo nativo | Pendente (caminho digitado) |
| Preview do vídeo / timeline | Pendente |
| Persistência de projetos | Pendente |
| Actions além de cut / concat / text_overlay | Fora do MVP atual |

---

## Mapa rápido de arquivos

```
src/App.tsx                          UI + invoke
scripts/setup-ollama-sidecar.mjs     Preparação do binário Ollama
src-tauri/tauri.conf.json            externalBin: binaries/ollama
src-tauri/capabilities/default.json  Permissões shell (spawn/execute/kill)
src-tauri/src/lib.rs                 Commands + bootstrap no setup
src-tauri/src/ollama/mod.rs          Estado, constantes, bootstrap
src-tauri/src/ollama/sidecar.rs      Spawn do ollama serve
src-tauri/src/ollama/client.rs       HTTP Ollama
src-tauri/src/ollama/plan.rs         Prompt/schema → EditPlan (Ollama-first)
src-tauri/src/ollama/heuristics/     Fallback de reparo (cut, etc.)
```
