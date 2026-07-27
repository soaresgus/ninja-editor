import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { OllamaProvider } from "./context/ollama";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <OllamaProvider>
      <App />
    </OllamaProvider>
  </React.StrictMode>,
);
