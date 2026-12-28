import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) } },
  clearScreen: false,
  server: { port: 5183, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "chrome120", sourcemap: false },
  test: { environment: "jsdom", include: ["tests/**/*.test.{ts,tsx}"] },
});
