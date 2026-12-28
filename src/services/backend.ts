import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { VelaEvent } from "@/types";

/** Lo que la interfaz necesita del exterior. */
export interface Backend {
  invoke: <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
  listen: (handler: (event: VelaEvent) => void) => Promise<() => void>;
  imageUrl: (source: string) => string;
  toggleFullscreen: () => Promise<void>;
}

const tauri: Backend = {
  invoke: (command, args) => invoke(command, args),
  listen: (handler) => listen<VelaEvent>("vela", (event) => handler(event.payload)),
  imageUrl: (source) => convertFileSrc(source, "vimg"),
  toggleFullscreen: async () => {
    const window = getCurrentWindow();
    await window.setFullscreen(!(await window.isFullscreen()));
  },
};

export let backend: Backend = tauri;

export function setBackend(replacement: Backend): void {
  backend = replacement;
}

/**
 * Fuera de Tauri (`npm run dev` en un navegador) se cargan datos simulados.
 * La condición `import.meta.env.DEV` deja ese módulo fuera de la compilación
 * final.
 */
export async function prepareBackend(): Promise<void> {
  if (import.meta.env.DEV && !isTauri()) {
    const { simulatedBackend } = await import("./simulated");
    backend = simulatedBackend;
  }
}
