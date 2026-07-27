import { OllamaStatus } from "@/types/ollama-status";
import { createContext, useContext, useState } from "react";

interface OllamaContextType {
    status: OllamaStatus | null;
    setStatus: (status: OllamaStatus) => void;
    bootstrapError: string | null;
    setBootstrapError: (error: string | null) => void;
    booting: boolean;
    setBooting: (booting: boolean) => void;
}

const OllamaContext = createContext<OllamaContextType>({
    status: null,
    setStatus: () => { },
    bootstrapError: null,
    setBootstrapError: () => { },
    booting: true,
    setBooting: () => { },
});

export function OllamaProvider({ children }: { children: React.ReactNode }) {
    const [status, setStatus] = useState<OllamaStatus | null>(null);
    const [bootstrapError, setBootstrapError] = useState<string | null>(null);
    const [booting, setBooting] = useState(true);

    return (
        <OllamaContext.Provider value={{
            status,
            setStatus,
            bootstrapError,
            setBootstrapError,
            booting,
            setBooting
        }}>
            {children}
        </OllamaContext.Provider>
    );
}

export function useOllama() {
    return useContext(OllamaContext);
}
