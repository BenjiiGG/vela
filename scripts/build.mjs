// Genera el instalador sin las carpetas de quien compila: Rust guarda en el
// ejecutable la ruta de cada archivo, y con ella el nombre de usuario.
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

const project = dirname(dirname(fileURLToPath(import.meta.url)));
const flags = [
  `--remap-path-prefix=${homedir()}=home`,
  `--remap-path-prefix=${project}=vela`,
];
const { status } = spawnSync("npx tauri build", {
  cwd: project,
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") },
  shell: true,
  stdio: "inherit",
});
process.exit(status ?? 1);
