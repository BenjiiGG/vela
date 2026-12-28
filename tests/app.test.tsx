import { QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/App";
import { type Backend, setBackend } from "@/services/backend";
import { queryClient } from "@/services/queries";
import { IDLE, useApp } from "@/stores/app";
import { useNavigation } from "@/stores/navigation";
import type {
  AddonDialog,
  AddonState,
  MediaItem,
  Offer,
  ProviderInfo,
  Settings,
  VelaEvent,
} from "@/types";
import { item } from "./helpers";

const ROOT = "plugin://plugin.video.x/";
const settings: Settings = {
  general: { startFullscreen: false, checkUpdates: true },
  appearance: { accent: "#8B9DFF", reduceMotion: true, scale: 100, cardSize: "medium", tvMode: false },
  playback: { fullscreen: true, hardwareDecoding: true },
  performance: { directoryTtlMinutes: 30, imageCacheMb: 512 },
  disabledProviders: [],
};
const provider: ProviderInfo = {
  id: "plugin.video.x", name: "Mi addon", version: "1.0", summary: null, icon: null, backdrop: null,
  root: ROOT, enabled: true, sections: [],
  capabilities: { browse: true, search: false, details: false, seasons: false, playback: true, settings: true },
};

let folders: Record<string, MediaItem[] | { code: string; message: string }>;
const official: AddonState = {
  id: "repository.xbmc.org", name: "Repositorio oficial de Kodi", version: "", kind: "repository",
  icon: null, origin: null, update: null, previous: null, problem: null, builtIn: true,
};
const offer: Offer = {
  id: "plugin.video.y", name: "Televisión pública", version: "2.0", author: "Alguien",
  summary: "Programas a la carta", description: "Todo el archivo.", icon: null, size: 2_000_000,
  kind: "video", origin: official.name, installed: null,
};

let interactive: boolean;
let addons: AddonState[];
let installed: ProviderInfo[];
let emit: (event: VelaEvent) => void;
const invoke = vi.fn((command: string, args: Record<string, unknown> = {}): Promise<unknown> => {
  switch (command) {
    case "settings_get": return Promise.resolve(settings);
    case "providers_list": return Promise.resolve(installed);
    case "playback_state": return Promise.resolve(IDLE);
    case "browse": {
      const result = folders[args.path as string] ?? [];
      // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
      if (!Array.isArray(result)) return Promise.reject(result);
      return Promise.resolve({ items: result, fetchedAt: Date.now(), stale: false, interactive });
    }
    case "import_sources":
      return Promise.resolve([
        { path: "C:\\Kodi", addons: [{ id: provider.id, name: "Mi addon", version: "1.0" }] },
      ]);
    case "import_addons":
      installed = [provider];
      return Promise.resolve([provider.id]);
    case "addons_state": return Promise.resolve({ addons, checkedAt: null, failed: [] });
    case "addons_catalog": return Promise.resolve({ offers: [offer], failed: ["El que falla"] });
    case "addon_locate":
      return Promise.resolve({ ...offer, id: "repository.y", name: "Otro", kind: "repository" });
    case "dialogs_list":
    case "my_list": case "history_list": case "pins_list": case "searches_list": case "search":
      return Promise.resolve([]);
    default: return Promise.resolve(null);
  }
});

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
  // Tampoco existen en jsdom.
  Element.prototype.scrollIntoView = () => undefined;
  navigator.getGamepads = () => [];
  // jsdom no calcula medidas: sin ellas la virtualización no monta nada.
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1200);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(800);
  invoke.mockClear();
  queryClient.clear();
  useApp.setState({
    playback: IDLE, videoOpen: false, toasts: [], dialogs: [], progress: [], searchText: "",
  });
  interactive = false;
  addons = [
    official,
    { ...official, id: provider.id, name: provider.name, kind: "video", version: "1.0", builtIn: false },
  ];
  installed = [provider];
  useNavigation.getState().open({ name: "home" });
  folders = {
    [ROOT]: [item({ id: "cine", title: "Cine", path: `${ROOT}cine` })],
    [`${ROOT}cine`]: [item({ id: "s", title: "Sintel", kind: "movie", year: 2010, path: `${ROOT}s` })],
    // Alfa repite los datos de la película en cada una de sus fuentes.
    [`${ROOT}s`]: [
      item({ id: "f", title: "Fuente 1", kind: "movie", year: 2010, playMode: "runPlugin", path: `${ROOT}f` }),
    ],
  };
  const backend = {
    invoke,
    listen: (handler: (event: VelaEvent) => void) => {
      emit = handler;
      return Promise.resolve(() => undefined);
    },
    imageUrl: (source: string) => source,
    toggleFullscreen: () => Promise.resolve(),
  };
  setBackend(backend as Backend);
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  vi.restoreAllMocks();
});

const start = () =>
  render(<QueryClientProvider client={queryClient}><App /></QueryClientProvider>);
const button = (name: string | RegExp) => screen.findByRole("button", { name });

describe("recorrido principal", () => {
  it("va del addon a la fuente y reproduce recordando la ficha", async () => {
    start();
    fireEvent.click(await button(/Mi addon/));
    fireEvent.click(await button("Cine"));
    fireEvent.click(await button(/Sintel/));
    expect(await screen.findByRole("heading", { level: 1, name: "Sintel" })).toBeTruthy();
    fireEvent.click(await button("Fuente 1"));
    await waitFor(() => {
      const played = invoke.mock.calls.find(([command]) => command === "play")?.[1];
      expect(played).toMatchObject({ item: { id: "f" }, context: { id: "s" }, startAt: null });
    });
  });

  it("Escape vuelve atrás y Ctrl+K busca", async () => {
    start();
    fireEvent.click(await button(/Mi addon/));
    await button("Cine");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(await screen.findByText("¿Qué te apetece ver?")).toBeTruthy();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(await screen.findByRole("searchbox")).toBeTruthy();
  });

  it("explica el fallo de una carpeta y deja reintentar", async () => {
    folders[ROOT] = { code: "addon", message: "La web no responde." };
    start();
    fireEvent.click(await button(/Mi addon/));
    expect(await screen.findByText("El addon no ha podido abrir esta carpeta")).toBeTruthy();
    folders[ROOT] = [item({ id: "ya", title: "Ya funciona", path: `${ROOT}ya` })];
    fireEvent.click(await button("Reintentar"));
    expect(await button("Ya funciona")).toBeTruthy();
  });

  it("espacio pausa mientras hay reproducción", async () => {
    start();
    await button(/Mi addon/);
    act(() => emit({ type: "playback", state: { ...IDLE, status: "playing", title: "Sintel", duration: 100 } }));
    expect(await screen.findByLabelText("Reproducción")).toBeTruthy();
    fireEvent.keyDown(document.body, { key: " " });
    expect(invoke).toHaveBeenCalledWith("playback_command", { command: { type: "togglePause" } });
  });

  it("trae los addons de Kodi la primera vez", async () => {
    installed = [];
    start();
    fireEvent.click(await button("Traer addons"));
    expect(await button(/Mi addon/)).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("import_addons", { path: "C:\\Kodi" });
  });

  it("vuelve a preguntar al entrar en un buscador, pero no al volver atrás", async () => {
    const asked = () =>
      invoke.mock.calls.filter(
        ([command, args]) => command === "browse" && args?.path === `${ROOT}cine`,
      ).map(([, args]) => args?.refresh);
    start();
    fireEvent.click(await button(/Mi addon/));
    interactive = true;
    fireEvent.click(await button("Cine"));
    fireEvent.click(await button(/Sintel/));
    await button("Fuente 1");
    fireEvent.keyDown(window, { key: "Escape" });
    await button(/Sintel/);
    expect(asked()).toEqual([false]);
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.click(await button("Cine"));
    await button(/Sintel/);
    expect(asked()).toEqual([false, true]);
  });

  it("sale de la carpeta si se cierra la pregunta sin contestar", async () => {
    folders[`${ROOT}cine`] = { code: "cancelled", message: "Cancelado." };
    start();
    fireEvent.click(await button(/Mi addon/));
    fireEvent.click(await button("Cine"));
    expect(await screen.findByRole("heading", { name: "Mi addon" })).toBeTruthy();
    expect(await button("Cine")).toBeTruthy();
  });
});

describe("instalar y actualizar addons", () => {
  const openAddons = async (tab?: string) => {
    start();
    fireEvent.click(await button(/^Addons/));
    if (tab) fireEvent.click(await screen.findByRole("tab", { name: tab }));
  };
  const calls = (name: string) =>
    invoke.mock.calls.filter(([command]) => command === name).map(([, args]) => args);

  it("avisa de una versión nueva y no la instala hasta que se pide", async () => {
    addons = addons.map((addon) => (addon.id === provider.id ? { ...addon, update: "1.1" } : addon));
    await openAddons();
    expect(await button("Addons, hay versiones nuevas")).toBeTruthy();
    expect(await screen.findByText("Hay una versión nueva, la 1.1. Tienes la 1.0.")).toBeTruthy();
    expect(calls("addon_update")).toEqual([]);
    fireEvent.click(await button("Actualizar"));
    expect(await screen.findByText("Mi addon actualizado")).toBeTruthy();
    expect(calls("addon_update")).toEqual([{ id: provider.id }]);
  });

  it("instala un addon del catálogo después de enseñarlo", async () => {
    await openAddons("Explorar");
    expect((await screen.findByRole("alert")).textContent).toContain("El que falla");
    fireEvent.change(screen.getByLabelText("Buscar addons"), { target: { value: "television" } });
    fireEvent.click(await button(/Televisión pública/));
    expect(await screen.findByText("Todo el archivo.")).toBeTruthy();
    expect(calls("addon_install")).toEqual([]);
    fireEvent.click(await button("Instalar"));
    await waitFor(() => expect(calls("addon_install")).toEqual([{ id: offer.id, found: false }]));
  });

  it("añade un repositorio por su dirección", async () => {
    await openAddons("Repositorios");
    fireEvent.change(await screen.findByLabelText("Dirección"), { target: { value: "e.org/repo" } });
    fireEvent.submit(screen.getByLabelText("Dirección").closest("form") as HTMLFormElement);
    fireEvent.click(await button("Añadir repositorio"));
    await waitFor(() => expect(calls("addon_install")).toEqual([{ id: "repository.y", found: true }]));
    expect(calls("addon_locate")).toEqual([{ address: "e.org/repo" }]);
  });

  it("para quitar un addon hay que confirmarlo, y conserva sus ajustes", async () => {
    await openAddons();
    fireEvent.click(await button("Más sobre Mi addon"));
    fireEvent.click(await button("Quitar de VELA"));
    expect(calls("addon_remove")).toEqual([]);
    fireEvent.click(await button("Quitar"));
    await waitFor(() => expect(calls("addon_remove")).toEqual([{ id: provider.id, data: false }]));
  });
});

describe("preguntas de los addons", () => {
  const ask = (dialog: Omit<AddonDialog, "id" | "addon"> & Record<string, unknown>) =>
    act(() =>
      emit({ type: "dialog", dialog: { id: 7, addon: provider.id, ...dialog } as AddonDialog }),
    );
  const answer = () =>
    invoke.mock.calls.filter(([command]) => command === "dialog_answer").map(([, args]) => args);

  beforeEach(async () => {
    start();
    await button(/Mi addon/);
  });

  it("responde con el texto escrito", () => {
    ask({ kind: "input", title: "Buscar", value: "", mode: "text" });
    const input = screen.getByRole("textbox", { name: "Buscar" });
    fireEvent.change(input, { target: { value: "Sintel" } });
    fireEvent.submit(input);
    expect(answer()).toEqual([{ id: 7, value: "Sintel" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("Escape cierra sin responder", () => {
    ask({ kind: "confirm", title: "¿Borrar?", text: "", no: "", yes: "", custom: "", autoclose: 0 });
    fireEvent.keyDown(window, { key: "Escape" });
    expect(answer()).toEqual([{ id: 7, value: null }]);
  });

  it("elige una opción o varias", () => {
    const options = ["A", "B", "C"].map((label) => ({ label, detail: "", image: "" }));
    ask({ kind: "select", title: "Calidad", options, selected: [1], autoclose: 0 });
    fireEvent.click(screen.getByRole("button", { name: "C" }));
    ask({ kind: "multiselect", title: "Idiomas", options, selected: [2], autoclose: 0 });
    fireEvent.click(screen.getByRole("checkbox", { name: "A" }));
    fireEvent.click(screen.getByRole("button", { name: "Aceptar" }));
    expect(answer()).toEqual([{ id: 7, value: 2 }, { id: 7, value: [0, 2] }]);
  });

  it("guarda solo lo cambiado de un formulario y respeta sus condiciones", () => {
    const base = { section: "", visible: true, enabled: true };
    ask({
      kind: "form", title: "Ajustes",
      fields: [
        { ...base, id: "cuenta", type: "bool", label: "Usar cuenta", value: false },
        { ...base, id: "nombre", type: "text", label: "Nombre", value: "", visible: "eq(-1,true)" },
        { ...base, id: "calidad", type: "list", label: "Calidad", value: 0, options: ["Alta", "Baja"] },
      ],
    });
    expect(screen.queryByLabelText("Nombre")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Usar cuenta" }));
    fireEvent.change(screen.getByLabelText("Nombre"), { target: { value: "vela" } });
    fireEvent.click(screen.getByRole("button", { name: "Alta" }));
    fireEvent.click(screen.getByRole("button", { name: "Baja" }));
    fireEvent.click(screen.getByRole("button", { name: "Guardar" }));
    expect(answer()).toEqual([
      { id: 7, value: { action: "ok", values: { cuenta: true, nombre: "vela", calidad: 1 } } },
    ]);
  });

  it("enseña lo que hace el addon y deja cancelarlo", () => {
    act(() =>
      emit({ type: "progress", id: 3, title: "Buscando", text: "Canal 2", percent: 20, background: false }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(invoke).toHaveBeenCalledWith("progress_cancel", { id: 3 });
    act(() => emit({ type: "progressClosed", id: 3 }));
    expect(screen.queryByText("Buscando")).toBeNull();
  });
});

describe("vídeo", () => {
  const playing = { ...IDLE, status: "playing", title: "Sintel", duration: 888, canSeek: true } as const;
  const commands = () =>
    invoke.mock.calls.filter(([command]) => command === "playback_command").map(([, args]) => args?.command);

  beforeEach(async () => {
    start();
    await button(/Mi addon/);
    act(() => {
      emit({ type: "playback", state: { ...playing } });
      emit({ type: "playbackStarted" });
    });
  });

  it("ocupa la ventana, y Escape vuelve a la interfaz sin pararlo", async () => {
    expect(screen.getByRole("dialog", { name: "Vídeo" })).toBeTruthy();
    expect(document.documentElement.dataset.video).toBe("open");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(await screen.findByLabelText("Reproducción")).toBeTruthy();
    expect(document.documentElement.dataset.video).toBeUndefined();
    expect(commands()).toEqual([]);
    fireEvent.click(screen.getAllByRole("button", { name: "Volver al vídeo" })[0] as HTMLElement);
    expect(screen.getByRole("dialog", { name: "Vídeo" })).toBeTruthy();
  });

  it("con los controles escondidos, las flechas laterales saltan", async () => {
    vi.useFakeTimers();
    fireEvent.keyDown(document.body, { key: "x" });
    await act(() => vi.advanceTimersByTimeAsync(5000));
    fireEvent.keyDown(document.body, { key: "ArrowRight" });
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(commands()).toEqual([{ type: "seekBy", value: 10 }]);
  });

  it("mover la barra con el teclado salta una sola vez, al soltar", async () => {
    vi.useFakeTimers();
    const bar = screen.getByLabelText("Posición");
    for (let press = 0; press < 3; press++) fireEvent.keyDown(bar, { key: "ArrowRight" });
    expect(commands()).toEqual([]);
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(commands()).toEqual([{ type: "seekTo", value: 30 }]);
  });
});
