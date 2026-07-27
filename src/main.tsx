import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { OllamaProvider } from "./context/ollama";
import { TooltipProvider } from "./components/ui/tooltip";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <OllamaProvider>
      <TooltipProvider>
        <App />
      </TooltipProvider>
    </OllamaProvider>
  </React.StrictMode>,
);
