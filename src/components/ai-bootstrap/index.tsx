import { OllamaStatus } from "@/types/ollama-status";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { useOllama } from "@/context/ollama";
import { Button } from "../ui/button";
import { RefreshCcwIcon } from "lucide-react";

export function AiBootstrap() {
    const { status, setStatus, bootstrapError, setBootstrapError, booting, setBooting } = useOllama();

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

    if (booting) {
        return (
            <section className="flex gap-2 items-center px-4 py-2 bg-yellow-500/20 border border-yellow-500 rounded-md w-fit" aria-live="polite">
                <span className="text-yellow-500">Subindo Ollama (IA) + {status?.model ?? "qwen2.5:0.5b"}…</span>
            </section>
        )
    }

    if (!booting && status?.ready) {
        return (
            <section className="flex gap-2 items-center px-4 py-2 bg-green-500/20 border border-green-500 rounded-md w-fit" aria-live="polite">
                <span className="text-green-500">Ollama (IA) pronto · {status.model}</span>
            </section>
        )
    }

    if (!booting && bootstrapError) {
        return (
            <section className="flex gap-2 items-center px-4 py-2 bg-red-500/20 border border-red-500 rounded-md w-fit" aria-live="polite">
                <span className="text-red-500">
                    Falha ao inicializar Ollama (IA)
                </span>
                <Button variant="default" size="sm" onClick={retryBootstrap}>
                    <RefreshCcwIcon className="w-4 h-4" />
                    Tentar novamente
                </Button>
            </section>
        )
    }

    return null;
}
