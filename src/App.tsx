import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

type OllamaStatus = {
  ready: boolean;
  model: string;
  base_url: string;
};

type EditPlan = {
  version: string;
  source_video: string;
  output_name: string;
  settings: { resolution: string; fps: number };
  actions: unknown[];
};

function App() {
  const [status, setStatus] = useState<OllamaStatus | null>(null);
  const [bootstrapError, setBootstrapError] = useState<string | null>(null);
  const [prompt, setPrompt] = useState(
    'Corta de 5 segundos até 18.5 e adiciona o texto "Início da Apresentação" no começo',
  );
  const [sourceVideo, setSourceVideo] = useState("caminho/para/video_input.mp4");
  const [plan, setPlan] = useState<EditPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [booting, setBooting] = useState(true);

  useEffect(() => {
    let unlistenReady: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenStart: (() => void) | undefined;

    async function setup() {
      try {
        const current = await invoke<OllamaStatus>("ollama_status");
        setStatus(current);
        if (current.ready) {
          setBooting(false);
        }
      } catch (e) {
        setBootstrapError(String(e));
        setBooting(false);
      }

      unlistenStart = await listen("ollama://bootstrap-start", () => {
        setBooting(true);
        setBootstrapError(null);
      });

      unlistenReady = await listen<OllamaStatus>("ollama://ready", (event) => {
        setStatus(event.payload);
        setBooting(false);
        setBootstrapError(null);
      });

      unlistenError = await listen<string>("ollama://error", (event) => {
        setBootstrapError(event.payload);
        setBooting(false);
      });
    }

    setup();

    return () => {
      unlistenReady?.();
      unlistenError?.();
      unlistenStart?.();
    };
  }, []);

  async function retryBootstrap() {
    setBooting(true);
    setBootstrapError(null);
    try {
      const next = await invoke<OllamaStatus>("ensure_ollama_ready");
      setStatus(next);
    } catch (e) {
      setBootstrapError(String(e));
    } finally {
      setBooting(false);
    }
  }

  async function generatePlan() {
    setLoading(true);
    setError(null);
    setPlan(null);
    try {
      const result = await invoke<EditPlan>("plan_edit", {
        prompt,
        sourceVideo,
      });
      setPlan(result);
      const next = await invoke<OllamaStatus>("ollama_status");
      setStatus(next);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  return (
    <main className="container editor">
      <header className="header">
        <h1>Ninja Editor</h1>
        <p className="subtitle">Edição de vídeo por prompt · MVP</p>
      </header>

      <section className="status-bar" aria-live="polite">
        {booting && <span className="pill pending">Subindo Ollama + {status?.model ?? "qwen2.5:0.5b"}…</span>}
        {!booting && status?.ready && (
          <span className="pill ok">Ollama pronto · {status.model}</span>
        )}
        {!booting && bootstrapError && (
          <span className="pill err">
            Falha no bootstrap: {bootstrapError}{" "}
            <button type="button" className="linkish" onClick={retryBootstrap}>
              Tentar de novo
            </button>
          </span>
        )}
      </section>

      <section className="panel">
        <label htmlFor="source-video">Vídeo de origem</label>
        <input
          id="source-video"
          value={sourceVideo}
          onChange={(e) => setSourceVideo(e.currentTarget.value)}
          placeholder="C:/videos/input.mp4"
        />

        <label htmlFor="prompt">Prompt</label>
        <textarea
          id="prompt"
          rows={4}
          value={prompt}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          placeholder='Ex.: Junta video1.mp4 e video2.mp4 e coloca "Fim" aos 10s'
        />

        <button type="button" onClick={generatePlan} disabled={loading || booting}>
          {loading ? "Gerando contrato…" : "Gerar contrato JSON"}
        </button>
      </section>

      {error && (
        <section className="panel error">
          <h2>Erro</h2>
          <pre>{error}</pre>
        </section>
      )}

      {plan && (
        <section className="panel">
          <h2>Contrato FFmpeg</h2>
          <pre className="json">{JSON.stringify(plan, null, 2)}</pre>
          <button type="button" onClick={() => navigator.clipboard.writeText(JSON.stringify(plan, null, 2))}>Copiar</button>
        </section>
      )}
    </main>
  );
}

export default App;
