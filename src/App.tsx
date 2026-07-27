import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { OllamaStatus } from "./types/ollama-status";
import { EditPlan } from "./types/edit-plan";
import { useOllama } from "./context/ollama";
import { AiBootstrap } from "./components/ai-bootstrap";
import { FileSelector } from "./components/file-selector";
import { VideoPlayer } from "./components/video-player";

function App() {

  const [prompt, setPrompt] = useState(
    'Corta de 5 segundos até 18.5 e adiciona o texto "Início da Apresentação" no começo',
  );
  const [sourceVideo, setSourceVideo] = useState<string | null>(null);
  const [plan, setPlan] = useState<EditPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const { setStatus, booting } = useOllama();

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
    <main className="flex flex-col gap-4 p-4 w-full h-full bg-background text-foreground">
      <AiBootstrap />

      <section className="grid grid-cols-2 gap-4">
        {sourceVideo ? (
          <VideoPlayer videoSrc={sourceVideo} />
        ) : (
          <FileSelector onChange={setSourceVideo} />
        )}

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
