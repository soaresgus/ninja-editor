import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { OllamaProvider } from "./context/ollama";
import { VideoProvider } from "./context/video";
import { TooltipProvider } from "./components/ui/tooltip";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <OllamaProvider>
      <VideoProvider>
        <TooltipProvider>
          <App />
        </TooltipProvider>
      </VideoProvider>
    </OllamaProvider>
  </React.StrictMode>,
);
