import { QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { prepareBackend } from "./services/backend";
import { queryClient } from "./services/queries";
import "./styles/index.css";

const root = document.getElementById("root");
if (!root) throw new Error("Falta #root en index.html");

void prepareBackend().then(() => {
  createRoot(root).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <App />
      </QueryClientProvider>
    </StrictMode>,
  );
});
