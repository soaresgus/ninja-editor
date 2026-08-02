import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { OllamaStatus } from "./types/ollama-status";
import { EditPlan } from "./types/edit-plan";
import { useOllama } from "./context/ollama";
import { useVideo } from "./context/video";
import { AiBootstrap } from "./components/ai-bootstrap";
import { FileSelector } from "./components/file-selector";
import { VideoPlayer } from "./components/video-player";
import { PromptField } from "./components/prompt-field";
import { Timeline } from "./components/timeline";

function App() {
  const [prompt, setPrompt] = useState('');
  const [plan, setPlan] = useState<EditPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const { setStatus, booting } = useOllama();
  const { sourceVideo, setSourceVideo } = useVideo();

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
      console.log('plan', result);
      const next = await invoke<OllamaStatus>("ollama_status");
      setStatus(next);
    } catch (e) {
      setError(String(e));
      console.error('error', e);
    } finally {
      setLoading(false);
    }
  }

  return (
    <main className="flex flex-col gap-4 p-4 w-full h-full bg-background text-foreground">
      <AiBootstrap />

      <section className="grid grid-cols-2 gap-4">
        <PromptField value={prompt} onChange={setPrompt} onSend={generatePlan} disabled={loading || booting || !sourceVideo} isLoading={loading} />

        {sourceVideo ? (
          <VideoPlayer />
        ) : (
          <FileSelector onChange={setSourceVideo} />
        )}
      </section>

      <Timeline />
    </main>
  );
}

export default App;
