// Junta las licencias de las bibliotecas de Rust y JavaScript que acaban en VELA.
// Las de mpv y WebView2 (`licenses/mpv.txt` y `licenses/webview2.txt`) van a mano.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const project = dirname(dirname(fileURLToPath(import.meta.url)));
const FILES = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

/** Las que no traen el texto, y otra del mismo proyecto que sí. */
const SAME_PROJECT = { "alloc-stdlib": "alloc-no-stdlib", selectors: "cssparser" };
/** Sus textos están en `webview2.txt`. */
const ELSEWHERE = /^webview2-com/;

function texts(folder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && FILES.test(entry.name))
    .map((entry) => readFileSync(join(folder, entry.name), "utf8").replaceAll("\r", "").trim())
    .filter(Boolean);
}

/** Cada texto, una sola vez, con todas las bibliotecas que lo usan. */
function write(file, title, libraries) {
  const groups = new Map();
  for (const { label, found } of libraries) {
    if (found.length === 0) throw new Error(`No encuentro la licencia de ${label}`);
    for (const text of found) {
      const key = text.replace(/\s+/g, " ");
      const group = groups.get(key) ?? { text, labels: new Set() };
      group.labels.add(label);
      groups.set(key, group);
    }
  }
  const line = "=".repeat(80);
  const list = libraries.map(({ label, license, source }) => `  ${label} (${license})\n    ${source}`);
  const body = [...groups.values()].map(
    ({ text, labels }) => `${line}\n${[...labels].join("\n")}\n${line}\n\n${text}\n`,
  );
  writeFileSync(join(project, "licenses", file), `${title}\n${line}\n\n${list.join("\n")}\n\n${body.join("\n")}`);
  console.log(`licenses/${file}: ${libraries.length} bibliotecas, ${groups.size} textos`);
}

function rust() {
  const run = (command) =>
    execSync(command, { cwd: join(project, "src-tauri"), encoding: "utf8", maxBuffer: 1 << 28 });
  const target = "x86_64-pc-windows-msvc";
  const { packages } = JSON.parse(run(`cargo metadata --locked --format-version 1 --filter-platform ${target}`));
  // Solo lo que va dentro del programa, no lo que sirve para compilarlo.
  const used = new Set(
    run(`cargo tree --locked --edges normal --target ${target} --prefix none --format "{p}"`)
      .split("\n")
      .map((entry) => entry.split(" ").slice(0, 2).join(" ").replace(" v", " ")),
  );
  const folder = (name) => dirname(packages.find((other) => other.name === name).manifest_path);
  return packages
    .filter(({ name, version }) => name !== "vela" && used.has(`${name} ${version}`))
    .map(({ name, version, license, manifest_path }) => {
      let found = texts(dirname(manifest_path));
      if (found.length === 0 && SAME_PROJECT[name]) found = texts(folder(SAME_PROJECT[name]));
      if (found.length === 0 && ELSEWHERE.test(name)) found = ["Ver webview2.txt."];
      return { label: `${name} ${version}`, license, found, source: `https://crates.io/crates/${name}/${version}` };
    });
}

function javascript() {
  const { packages } = JSON.parse(readFileSync(join(project, "package-lock.json"), "utf8"));
  return Object.entries(packages)
    // De Tailwind acaban en VELA los estilos, aunque solo se use al compilar.
    .filter(([path, entry]) => path && (!entry.dev || path === "node_modules/tailwindcss") && !entry.optional && existsSync(join(project, path)))
    .map(([path, { version, license }]) => {
      const name = path.replace(/.*node_modules\//, "");
      const source = `https://www.npmjs.com/package/${name}/v/${version}`;
      return { label: `${name} ${version}`, license, found: texts(join(project, path)), source };
    });
}

write("rust.txt", "Bibliotecas de Rust incluidas en vela.exe", rust());
write("javascript.txt", "Bibliotecas de JavaScript y tipografía de la interfaz", javascript());
