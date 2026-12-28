/**
 * DATOS SIMULADOS. Solo para diseñar la interfaz en un navegador, sin Tauri ni
 * addons (`npm run dev`). No se incluye en la compilación final y no representa
 * ninguna función terminada.
 */
import type {
  AddonDialog,
  AddonState,
  HistoryEntry,
  MediaItem,
  Offer,
  Pin,
  PlaybackState,
  PlayerCommand,
  ProviderInfo,
  Settings,
  VelaEvent,
} from "@/types";
import type { Backend } from "./backend";

const ADDON = "plugin.video.simulado";
const ROOT = `plugin://${ADDON}/`;

const base: MediaItem = {
  id: "", providerId: ADDON, kind: "folder", title: "", path: "", playMode: "none",
  originalTitle: null, showTitle: null, plot: null, year: null, runtimeSeconds: null, rating: null,
  genres: [], directors: [], cast: [], trailer: null, season: null, episode: null, poster: null,
  thumbnail: null, backdrop: null, watched: false, resume: null,
};

const make = (item: Partial<MediaItem> & Pick<MediaItem, "title" | "path">): MediaItem => ({
  ...base,
  id: item.path,
  ...item,
});

/** Paisaje inventado, distinto para cada título. */
function scene(seed: number, width: number, height: number): string {
  const hue = (seed * 67) % 360;
  const ridge = (level: number, shade: number) => {
    const points = Array.from({ length: 9 }, (_, index) => {
      const wave = Math.sin(index * 1.7 + seed * (level + 1)) * height * 0.09;
      return `${(index / 8) * width},${height * (0.45 + level * 0.17) + wave}`;
    });
    return `<polygon points="0,${height} ${points.join(" ")} ${width},${height}" fill="hsl(${hue + level * 14} 34% ${shade}%)"/>`;
  };
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}"><rect width="100%" height="100%" fill="hsl(${hue + 40} 42% 52%)"/><circle cx="${width * 0.68}" cy="${height * 0.3}" r="${height * 0.09}" fill="hsl(${hue + 60} 80% 84%)"/>${ridge(0, 38)}${ridge(1, 25)}${ridge(2, 13)}</svg>`;
}

const movies = [
  "La marea lenta", "Faro de invierno", "Kilómetro cero", "Los días de sal", "Norte magnético",
  "El último tranvía", "Cartas desde Ítaca", "Bajo la escarcha", "Un verano de más", "La isla cóncava",
  "Ceniza y miel", "Viento de levante", "Las horas largas", "El peso del agua", "Domingo eterno",
].map((title, index) =>
  make({
    title,
    path: `${ROOT}peli/${index}`,
    kind: "movie",
    year: 2024 - index,
    runtimeSeconds: 5400 + index * 340,
    rating: 6.4 + ((index * 7) % 24) / 10,
    genres: [["Drama", "Aventuras"], ["Misterio"], ["Comedia", "Romance"]][index % 3] ?? [],
    directors: ["Persona Inventada"],
    plot: "Sinopsis de ejemplo para comprobar cómo respira el texto. Una farera vuelve al pueblo que dejó hace veinte años y encuentra la costa cambiada, a su hermano desaparecido y un barco que nadie quiere nombrar.",
    poster: `poster:${index}`,
    backdrop: `backdrop:${index}`,
  }),
);

const folders: Record<string, MediaItem[]> = {
  [ROOT]: [
    make({ title: "Estrenos", path: `${ROOT}estrenos` }),
    make({ title: "Series", path: `${ROOT}series` }),
    make({ title: "Por género", path: `${ROOT}generos` }),
    make({ title: "Carpeta vacía", path: `${ROOT}vacia` }),
    make({ title: "Carpeta que falla", path: `${ROOT}error` }),
    make({ title: "Buscar (pregunta)", path: `${ROOT}buscar` }),
    make({ title: "Tarda y avisa", path: `${ROOT}lenta` }),
  ],
  [`${ROOT}estrenos`]: Array.from({ length: 20 }, (_, page) =>
    movies.map((movie) => ({ ...movie, id: `${movie.id}-${page}`, path: `${movie.path}?p=${page}` })),
  ).flat(),
  [`${ROOT}generos`]: ["Acción", "Animación", "Comedia", "Documental", "Drama", "Misterio"].map(
    (title) => make({ title, path: `${ROOT}estrenos#${title}` }),
  ),
  [`${ROOT}series`]: [
    make({
      title: "Archipiélago", path: `${ROOT}serie`, kind: "series", year: 2022, poster: "poster:21",
      backdrop: "backdrop:21", rating: 8.1, genres: ["Drama"],
      plot: "Serie de ejemplo con dos temporadas.",
    }),
  ],
  [`${ROOT}serie`]: [1, 2].map((season) =>
    make({ title: `Temporada ${season}`, path: `${ROOT}serie/${season}`, kind: "season", season }),
  ),
  [`${ROOT}vacia`]: [],
};
for (const season of [1, 2]) {
  folders[`${ROOT}serie/${season}`] = Array.from({ length: 8 }, (_, index) =>
    make({
      title: `Episodio de ejemplo ${index + 1}`, path: `${ROOT}serie/${season}/${index}`,
      kind: "episode", playMode: "open", showTitle: "Archipiélago", season, episode: index + 1,
      runtimeSeconds: 2900, thumbnail: `backdrop:${index + season * 10}`,
      plot: "Descripción breve del episodio para comprobar la lista.", watched: season === 1 && index < 3,
    }),
  );
}
const sources = ["Servidor A [1080p]", "Servidor B [720p]", "Servidor C [4K]"];

let settings: Settings = {
  general: { startFullscreen: false, checkUpdates: true },
  appearance: { accent: "#8B9DFF", reduceMotion: false, scale: 100, cardSize: "medium", tvMode: false },
  playback: { fullscreen: false, hardwareDecoding: true },
  performance: { directoryTtlMinutes: 30, imageCacheMb: 512 },
  disabledProviders: [],
};
let pins: Pin[] = [
  { id: "1", title: "Estrenos", providerId: ADDON, path: `${ROOT}estrenos`, position: 1, hidden: false },
  { id: "2", title: "Series", providerId: ADDON, path: `${ROOT}series`, position: 2, hidden: false },
];
let list: MediaItem[] = movies.slice(4, 9);
let history: HistoryEntry[] = movies.slice(0, 3).map((item, index) => ({
  item, context: null, position: 1200 + index * 900, total: 6000, watched: false,
  updatedAt: Date.now() - index * 7_200_000,
}));
let playback: PlaybackState = {
  status: "idle", item: null, context: null, title: null, position: 0, duration: 0, canSeek: true,
  buffering: false, volume: 80, muted: false,
  audioTracks: [{ index: 0, label: "Español" }, { index: 1, label: "Inglés" }], audioTrack: 0,
  subtitles: [{ index: 0, label: "Español" }], subtitle: null, error: null,
};

const provider: ProviderInfo = {
  id: ADDON, name: "Addon simulado", version: "0.0", summary: "Datos inventados para diseñar",
  icon: null, backdrop: null, root: ROOT, enabled: true,
  capabilities: {
    browse: true, search: false, details: false, seasons: false, playback: true, settings: true,
  },
  sections: [
    { id: "s1", title: "Estrenos", path: `${ROOT}estrenos`, kind: "movie" },
    { id: "s2", title: "Series", path: `${ROOT}series`, kind: "series" },
  ],
};
/** `?primera` en la dirección enseña la pantalla del primer uso. */
let imported = !location.search.includes("primera");

let nextId = 1;
const REPOSITORY = "repository.simulado";
const installedAddon = (state: Partial<AddonState> & Pick<AddonState, "id" | "name">): AddonState => ({
  version: "1.0", kind: "repository", icon: null, origin: null, update: null, previous: null,
  problem: null, builtIn: false, ...state,
});
let addons: AddonState[] = [
  installedAddon({ id: "oficial", name: "Repositorio de ejemplo", version: "", builtIn: true }),
  installedAddon({
    id: ADDON, name: "Addon simulado", kind: "video", version: "3.12.4", update: "3.12.4.fix19",
    origin: "Repositorio simulado",
  }),
  installedAddon({ id: "repository.local", name: "Repositorio que no sirve", problem: "Esa dirección es de este equipo o de la red local." }),
];
const offer = (id: string, name: string, more: Partial<Offer> = {}): Offer => ({
  id, name, version: "1.4.0", author: "Autoría inventada", summary: "Resumen de ejemplo del addon.",
  description: "Descripción más larga, con lo que ofrece y lo que hace falta para usarlo.",
  icon: `poster:${name.length}`, size: 4_300_000, kind: "video", origin: "Repositorio de ejemplo",
  installed: null, ...more,
});
const change = async (title: string, apply: () => void) => {
  const id = nextId++;
  for (let percent = 0; percent < 100; percent += 20) {
    emit({ type: "progress", id, title, text: "Pieza de ejemplo", percent, background: true });
    await new Promise((resolve) => setTimeout(resolve, 400));
  }
  apply();
  emit({ type: "progressClosed", id });
  emit({ type: "addonsChanged" });
};
const patch = (id: unknown, values: Partial<AddonState>) => {
  addons = addons.map((addon) => (addon.id === id ? { ...addon, ...values } : addon));
};

const handlers = new Set<(event: VelaEvent) => void>();
const emit = (event: VelaEvent) => handlers.forEach((handler) => handler(event));
const setPlayback = (patch: Partial<PlaybackState>) => {
  playback = { ...playback, ...patch };
  emit({ type: "playback", state: playback });
};

const waiting = new Map<number, (value: unknown) => void>();
type Question = AddonDialog extends infer D ? (D extends AddonDialog ? Omit<D, "id" | "addon"> : never) : never;
const ask = (question: Question) =>
  new Promise<unknown>((resolve) => {
    const id = nextId++;
    waiting.set(id, resolve);
    emit({ type: "dialog", dialog: { ...question, id, addon: ADDON } });
  });
const field = { section: "Cuenta", visible: true, enabled: true } as const;

type Args = Record<string, unknown>;

const commands: Record<string, (args: Args) => unknown> = {
  import_sources: () => [
    { path: "C:\\Ejemplo\\Kodi", addons: [{ id: ADDON, name: "Addon simulado", version: "0.0" }] },
  ],
  import_addons: async () => {
    await new Promise((resolve) => setTimeout(resolve, 1500));
    imported = true;
    return [ADDON];
  },
  addons_state: () => ({
    addons: imported ? addons : addons.filter((addon) => addon.builtIn),
    checkedAt: Date.now() - 180_000, failed: [],
  }),
  addons_check: () => new Promise((resolve) => setTimeout(resolve, 1200)),
  addons_catalog: async () => {
    await new Promise((resolve) => setTimeout(resolve, 900));
    return {
      offers: [
        offer(ADDON, "Addon simulado", { version: "3.12.4.fix19", installed: addons.find((addon) => addon.id === ADDON)?.version ?? null }),
        ...["Archivo de películas mudas", "Cine de barrio", "Documentales del mar", "Informativos regionales", "Cortos de animación", "Conferencias en vídeo", "Conciertos"].map(
          (name, index) => offer(`plugin.video.ejemplo${index}`, name),
        ),
      ],
      failed: [],
    };
  },
  addon_locate: async (args) => {
    await new Promise((resolve) => setTimeout(resolve, 900));
    if ((args.address as string).includes("nada")) {
      // eslint-disable-next-line @typescript-eslint/only-throw-error
      throw { code: "invalid_input", message: "En esa dirección no hay ningún repositorio de Kodi." };
    }
    return offer(REPOSITORY, "Repositorio simulado", { kind: "repository", origin: null, icon: null });
  },
  addon_open_file: () => null,
  addon_install: (args) =>
    change("Instalando", () => {
      if (args.id === REPOSITORY) {
        addons = [...addons, installedAddon({ id: REPOSITORY, name: "Repositorio simulado" })];
      }
    }),
  addon_update: (args) =>
    change("Actualizando Addon simulado", () =>
      patch(args.id, { version: "3.12.4.fix19", previous: "3.12.4", update: null }),
    ),
  addon_restore: (args) =>
    change("Volviendo a la versión anterior", () =>
      patch(args.id, { version: "3.12.4", previous: "3.12.4.fix19", update: "3.12.4.fix19" }),
    ),
  addon_remove: (args) =>
    change("Quitando", () => {
      if (args.id === ADDON) imported = false;
      addons = addons.filter((addon) => addon.id !== args.id);
      emit({ type: "providersChanged" });
    }),
  dialogs_list: () => [],
  dialog_answer: (args) => {
    waiting.get(args.id as number)?.(args.value);
    waiting.delete(args.id as number);
  },
  progress_cancel: (args) => emit({ type: "progressClosed", id: args.id as number }),
  pick_path: () => "C:\\Ejemplo\\Descargas",
  addon_settings: () => {
    void ask({
      kind: "form", title: "Addon simulado", extra: "Valores por defecto",
      fields: [
        { ...field, id: "activa", type: "bool", label: "Usar una cuenta", value: false },
        { ...field, id: "usuario", type: "text", label: "Usuario", value: "", enabled: "eq(-1,true)" },
        { ...field, id: "clave", type: "password", label: "Contraseña", value: "", enabled: "eq(-2,true)" },
        { ...field, section: "Vídeo", id: "calidad", type: "list", label: "Calidad preferida", value: 1, options: ["4K", "1080p", "720p"] },
        { ...field, section: "Vídeo", id: null, type: "separator", label: "Servidores" },
        { ...field, section: "Vídeo", id: "tiempo", type: "number", label: "Segundos de espera", value: "10" },
        { ...field, section: "Vídeo", id: "probar", type: "action", label: "Comprobar servidores" },
      ],
    });
  },
  settings_get: () => settings,
  settings_set: (args) => (settings = args.settings as Settings),
  providers_list: () =>
    imported ? [{ ...provider, enabled: !settings.disabledProviders.includes(ADDON) }] : [],
  browse: async (args) => {
    const path = (args.path as string).replace(/[?#].*$/, "");
    await new Promise((resolve) => setTimeout(resolve, 350));
    if (path.endsWith("/error")) {
      // eslint-disable-next-line @typescript-eslint/only-throw-error
      throw { code: "addon", message: "La web de la que se alimenta no responde. Prueba dentro de un rato." };
    }
    if (path.endsWith("/buscar")) {
      const text = await ask({ kind: "input", title: "Buscar en el addon", value: "", mode: "text" });
      // eslint-disable-next-line @typescript-eslint/only-throw-error
      if (!text) throw { code: "cancelled", message: "Cancelado." };
      return { items: movies.slice(0, 6), fetchedAt: Date.now(), stale: false, interactive: true };
    }
    if (path.endsWith("/lenta")) {
      const id = nextId++;
      for (let percent = 0; percent <= 100; percent += 10) {
        emit({ type: "progress", id, title: "Buscando en los canales", text: `Canal ${percent / 10 + 1} de 11`, percent, background: false });
        await new Promise((resolve) => setTimeout(resolve, 500));
      }
      emit({ type: "progressClosed", id });
      return { items: movies, fetchedAt: Date.now(), stale: false, interactive: false };
    }
    const items =
      folders[path] ??
      (path.includes("/peli/")
        ? sources.map((title) =>
            make({ title, path: `${path}/${title}`, kind: "movie", playMode: "runPlugin" }),
          )
        : []);
    return { items, fetchedAt: Date.now(), stale: false, interactive: false };
  },
  search: (args) =>
    args.providerId
      ? []
      : movies.filter((movie) =>
          movie.title.toLowerCase().includes((args.query as string).toLowerCase()),
        ),
  searches_list: () => ["faro", "archipiélago"],
  my_list: () => (imported ? list : []),
  my_list_set: (args) => {
    const item = args.item as MediaItem;
    list = list.filter((other) => other.id !== item.id);
    if (args.present) list = [item, ...list];
  },
  history_list: () => (imported ? history : []),
  history_remove: (args) => {
    history = args.id === null ? [] : history.filter((entry) => entry.item.id !== args.id);
  },
  pins_list: () => (imported ? pins : []),
  pins_add: (args) => {
    pins = [...pins, { ...(args as unknown as Pin), id: args.path as string, position: 9, hidden: false }];
  },
  pins_replace: (args) => {
    pins = args.pins as Pin[];
  },
  playback_state: () => playback,
  playback_cancel: () => setPlayback({ status: "idle" }),
  play: (args) => {
    const item = args.item as MediaItem;
    const context = args.context as MediaItem | null;
    setPlayback({
      status: "preparing", item, context, title: (context ?? item).title, duration: 6000,
      position: (args.startAt as number | null) ?? 0,
    });
    void (async () => {
      const choice = await ask({
        kind: "select", title: "Elige la calidad", selected: [1], autoclose: 0,
        options: ["4K", "1080p", "720p"].map((label) => ({ label, detail: "Servidor A", image: "" })),
      });
      if (choice === null) {
        setPlayback({ status: "idle" });
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, 1200));
      if (playback.status !== "preparing") return;
      setPlayback({ status: "playing" });
      emit({ type: "playbackStarted" });
    })();
  },
  playback_command: (args) => {
    const command = args.command as PlayerCommand;
    if (command.type === "stop") {
      setPlayback({ status: "idle" });
      emit({ type: "playbackFinished" });
    }
    if (command.type === "togglePause") {
      setPlayback({ status: playback.status === "paused" ? "playing" : "paused" });
    }
    if (command.type === "seekTo") setPlayback({ position: command.value });
    if (command.type === "seekBy") setPlayback({ position: playback.position + command.value });
    if (command.type === "setVolume") setPlayback({ volume: command.value });
    if (command.type === "toggleMute") setPlayback({ muted: !playback.muted });
    if (command.type === "setAudio") setPlayback({ audioTrack: command.value });
    if (command.type === "setSubtitle") setPlayback({ subtitle: command.value });
  },
  diagnostics: () => ({
    velaVersion: "simulada", addonsFolder: "C:\\Ejemplo\\VELA", imageCacheBytes: 48_000_000,
    timings: [
      { addon: ADDON, millis: 812, warm: false, ok: true },
      { addon: ADDON, millis: 190, warm: true, ok: true },
    ],
  }),
};

export const simulatedBackend: Backend = {
  invoke: async <T>(command: string, args: Args = {}) =>
    (await commands[command]?.(args)) as T,
  listen: (handler) => {
    handlers.add(handler);
    return Promise.resolve(() => handlers.delete(handler));
  },
  imageUrl: (source) => {
    const [kind, seed] = source.split(":");
    const [width, height]: [number, number] = kind === "poster" ? [400, 600] : [1600, 900];
    return `data:image/svg+xml,${encodeURIComponent(scene(Number(seed) + 1, width, height))}`;
  },
  toggleFullscreen: () => Promise.resolve(),
};
