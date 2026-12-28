// Espejo de `src-tauri/src/models`, `config` y `services/core.rs`.

export type MediaKind = "movie" | "series" | "season" | "episode" | "video" | "folder";
export type PlayMode = "none" | "open" | "runPlugin";

export interface Resume {
  position: number;
  total: number;
}

export interface CastMember {
  name: string;
  role: string | null;
  thumbnail: string | null;
}

export interface MediaItem {
  id: string;
  providerId: string;
  kind: MediaKind;
  title: string;
  path: string;
  playMode: PlayMode;
  originalTitle: string | null;
  showTitle: string | null;
  plot: string | null;
  year: number | null;
  runtimeSeconds: number | null;
  rating: number | null;
  genres: string[];
  directors: string[];
  cast: CastMember[];
  trailer: string | null;
  season: number | null;
  episode: number | null;
  poster: string | null;
  thumbnail: string | null;
  backdrop: string | null;
  watched: boolean;
  resume: Resume | null;
}

export interface Capabilities {
  browse: boolean;
  search: boolean;
  details: boolean;
  seasons: boolean;
  playback: boolean;
  settings: boolean;
}

/** Lista que un addon ofrece ya hecha. */
export interface Section {
  id: string;
  title: string;
  path: string;
  kind: MediaKind;
}

export interface ProviderInfo {
  id: string;
  name: string;
  version: string | null;
  summary: string | null;
  icon: string | null;
  backdrop: string | null;
  root: string;
  enabled: boolean;
  capabilities: Capabilities;
  sections: Section[];
}

export interface DirectoryPage {
  items: MediaItem[];
  fetchedAt: number;
  stale: boolean;
  /** Salió de una pregunta: volver a entrar vuelve a preguntar. */
  interactive: boolean;
}

export interface Pin {
  id: string;
  title: string;
  providerId: string;
  path: string;
  position: number;
  hidden: boolean;
}

export interface HistoryEntry {
  item: MediaItem;
  context: MediaItem | null;
  position: number;
  total: number;
  watched: boolean;
  updatedAt: number;
}

export interface Track {
  index: number;
  label: string;
}

export type PlaybackStatus = "idle" | "preparing" | "playing" | "paused";

export interface PlaybackState {
  status: PlaybackStatus;
  item: MediaItem | null;
  context: MediaItem | null;
  title: string | null;
  position: number;
  duration: number;
  canSeek: boolean;
  buffering: boolean;
  volume: number;
  muted: boolean;
  audioTracks: Track[];
  audioTrack: number | null;
  subtitles: Track[];
  subtitle: number | null;
  error: string | null;
}

export type PlayerCommand =
  | { type: "togglePause" }
  | { type: "stop" }
  | { type: "seekTo"; value: number }
  | { type: "seekBy"; value: number }
  | { type: "setVolume"; value: number }
  | { type: "toggleMute" }
  | { type: "setAudio"; value: number }
  | { type: "setSubtitle"; value: number | null };

export interface DialogOption {
  label: string;
  detail: string;
  image: string;
}

/** `true`, `false` o una condición de Kodi, como `eq(-1,true)`. */
export type Condition = boolean | string;

export interface FormField {
  id: string | null;
  type: "bool" | "list" | "text" | "password" | "number" | "label" | "separator" | "action";
  label: string;
  section: string;
  value?: boolean | number | string | null;
  options?: string[] | null;
  stored?: string[] | null;
  min?: number | null;
  max?: number | null;
  visible: Condition;
  enabled: Condition;
}

export interface FormAnswer {
  /** `ok`, `cancel`, `extra` o el identificador de un campo `action`. */
  action: string;
  values: Record<string, boolean | number | string>;
}

/** Pregunta de un addon. Se queda esperando hasta que se responde. */
export type AddonDialog = { id: number; addon: string; title: string } & (
  | { kind: "ok" | "text"; text: string }
  | { kind: "confirm"; text: string; no: string; yes: string; custom: string; autoclose: number }
  | { kind: "select"; options: DialogOption[]; selected: number[]; autoclose: number }
  | { kind: "multiselect"; options: DialogOption[]; selected: number[]; autoclose: number }
  | { kind: "input"; value: string; mode: "text" | "number" | "password" }
  | { kind: "browse"; value: string; mode: "folder" | "file" }
  | { kind: "form"; fields: FormField[]; extra?: string }
);

export interface AddonProgress {
  id: number;
  title: string;
  text: string;
  percent: number;
  background: boolean;
}

/** Instalación de Kodi de la que se pueden traer addons. */
export interface ImportSource {
  path: string;
  addons: { id: string; name: string; version: string }[];
}

export type AddonKind = "video" | "repository" | "other";

/** Un addon que se puede instalar. */
export interface Offer {
  id: string;
  name: string;
  version: string;
  author: string | null;
  summary: string | null;
  description: string | null;
  icon: string | null;
  size: number | null;
  kind: AddonKind;
  origin: string | null;
  /** Versión que ya está en VELA. */
  installed: string | null;
}

export interface Catalog {
  offers: Offer[];
  /** Repositorios que no han respondido. */
  failed: string[];
}

/** Un addon de vídeo o un repositorio que ya está en VELA. */
export interface AddonState {
  id: string;
  name: string;
  version: string;
  kind: AddonKind;
  icon: string | null;
  origin: string | null;
  /** Versión nueva disponible. */
  update: string | null;
  /** Versión guardada a la que se puede volver. */
  previous: string | null;
  problem: string | null;
  builtIn: boolean;
}

export interface AddonsState {
  addons: AddonState[];
  checkedAt: number | null;
  failed: string[];
}

export type CardSize = "small" | "medium" | "large";

export interface Settings {
  general: { startFullscreen: boolean; checkUpdates: boolean };
  appearance: {
    accent: string;
    reduceMotion: boolean;
    scale: number;
    cardSize: CardSize;
    tvMode: boolean;
  };
  playback: { fullscreen: boolean; hardwareDecoding: boolean };
  performance: { directoryTtlMinutes: number; imageCacheMb: number };
  disabledProviders: string[];
}

export interface Diagnostics {
  velaVersion: string;
  addonsFolder: string;
  timings: { addon: string; millis: number; warm: boolean; ok: boolean }[];
  imageCacheBytes: number;
}

export type VelaEvent =
  | { type: "providersChanged" }
  | { type: "addonsChanged" }
  | { type: "directoryUpdated"; path: string }
  | { type: "dialog"; dialog: AddonDialog }
  | { type: "dialogClosed"; id: number }
  | ({ type: "progress" } & AddonProgress)
  | { type: "progressClosed"; id: number }
  | { type: "toast"; title: string; text: string; error: boolean }
  | { type: "navigate"; path: string; replace: boolean }
  | { type: "refresh" }
  | { type: "playback"; state: PlaybackState }
  | { type: "playbackStarted" }
  | { type: "playbackFinished" }
  | { type: "historyChanged" };

export interface VelaError {
  code: string;
  message: string;
}

export type SettingsSection =
  | "general"
  | "appearance"
  | "home"
  | "playback"
  | "performance"
  | "diagnostics";

export type AddonsTab = "installed" | "explore" | "repositories";

export type Route =
  | { name: "home" }
  | { name: "search" }
  | { name: "movies" }
  | { name: "series" }
  | { name: "list" }
  | { name: "history" }
  | { name: "addons"; tab: AddonsTab }
  | { name: "settings"; section: SettingsSection }
  | { name: "browse"; providerId: string; path: string; title: string }
  | { name: "detail"; item: MediaItem };
