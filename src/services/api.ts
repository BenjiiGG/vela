import type {
  AddonDialog,
  AddonsState,
  Catalog,
  Diagnostics,
  DirectoryPage,
  HistoryEntry,
  ImportSource,
  MediaItem,
  Offer,
  Pin,
  PlaybackState,
  PlayerCommand,
  ProviderInfo,
  Settings,
  VelaError,
} from "@/types";
import { backend } from "./backend";

let nextRequest = 0;

const call = <T>(command: string, args?: Record<string, unknown>): Promise<T> =>
  backend.invoke<T>(command, args);

export const api = {
  settings: () => call<Settings>("settings_get"),
  saveSettings: (settings: Settings) => call<Settings>("settings_set", { settings }),

  providers: () => call<ProviderInfo[]>("providers_list"),
  /** Llegan como un diálogo más. */
  openAddonSettings: (id: string) => call<null>("addon_settings", { id }),
  importSources: () => call<ImportSource[]>("import_sources"),
  importAddons: (path: string) => call<string[]>("import_addons", { path }),

  addons: () => call<AddonsState>("addons_state"),
  /** Pregunta por versiones nuevas; no instala nada. */
  checkAddons: () => call<null>("addons_check"),
  catalog: () => call<Catalog>("addons_catalog"),
  locateAddon: (address: string) => call<Offer>("addon_locate", { address }),
  /** Abre el selector de Windows; `null` si se cancela. */
  openAddonFile: () => call<Offer | null>("addon_open_file"),
  /** Con `found`, lo que acaba de encontrar `locateAddon` u `openAddonFile`. */
  installAddon: (id: string, found: boolean) => call<null>("addon_install", { id, found }),
  updateAddon: (id: string) => call<null>("addon_update", { id }),
  restoreAddon: (id: string) => call<null>("addon_restore", { id }),
  removeAddon: (id: string, data: boolean) => call<null>("addon_remove", { id, data }),

  dialogs: () => call<AddonDialog[]>("dialogs_list"),
  /** `null` cierra la pregunta sin responder. */
  answerDialog: (id: number, value: unknown) => call<null>("dialog_answer", { id, value }),
  cancelProgress: (id: number) => call<null>("progress_cancel", { id }),
  /** Abre el selector de Windows; `null` si se cancela. */
  pickPath: (folder: boolean) => call<string | null>("pick_path", { folder }),

  /** Al abortar `signal` se para el addon, salvo que alguien más espere lo mismo. */
  browse: async (
    providerId: string,
    path: string,
    refresh: boolean,
    signal?: AbortSignal,
  ): Promise<DirectoryPage> => {
    const request = `b${String(++nextRequest)}`;
    const cancel = () => void call("cancel_request", { request }).catch(() => undefined);
    signal?.addEventListener("abort", cancel, { once: true });
    try {
      return await call<DirectoryPage>("browse", { providerId, path, refresh, request });
    } finally {
      signal?.removeEventListener("abort", cancel);
    }
  },
  search: (query: string, providerId: string | null) =>
    call<MediaItem[]>("search", { query, providerId }),
  searches: () => call<string[]>("searches_list"),
  rememberSearch: (query: string) => call<null>("searches_remember", { query }),
  clearSearches: () => call<null>("searches_clear"),

  play: (item: MediaItem, context: MediaItem | null, startAt: number | null) =>
    call<null>("play", { item, context, startAt }),
  playback: () => call<PlaybackState>("playback_state"),
  cancelPlayback: () => call<null>("playback_cancel"),
  player: (command: PlayerCommand) => call<null>("playback_command", { command }),

  myList: () => call<MediaItem[]>("my_list"),
  setInMyList: (item: MediaItem, present: boolean) => call<null>("my_list_set", { item, present }),
  history: () => call<HistoryEntry[]>("history_list"),
  removeHistory: (id: string | null) => call<null>("history_remove", { id }),
  markWatched: (entry: HistoryEntry) => call<null>("history_mark_watched", { entry }),

  pins: () => call<Pin[]>("pins_list"),
  addPin: (title: string, providerId: string, path: string) =>
    call<null>("pins_add", { title, providerId, path }),
  replacePins: (pins: Pin[]) => call<null>("pins_replace", { pins }),

  clearCache: () => call<null>("cache_clear"),
  diagnostics: () => call<Diagnostics>("diagnostics"),
};

export function toVelaError(error: unknown): VelaError {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    return { code: String(error.code), message: String(error.message) };
  }
  return { code: "unknown", message: error instanceof Error ? error.message : String(error) };
}
