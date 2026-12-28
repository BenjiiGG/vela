import {
  QueryClient,
  useMutation,
  useMutationState,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useApp } from "@/stores/app";
import type { DirectoryPage, MediaItem, Offer, Pin, Settings } from "@/types";
import { api, toVelaError } from "./api";

export const keys = {
  settings: ["settings"],
  providers: ["providers"],
  myList: ["my-list"],
  history: ["history"],
  pins: ["pins"],
  searches: ["searches"],
  sources: ["import-sources"],
  addons: ["addons"],
  catalog: ["catalog"],
  browse: (path: string) => ["browse", path],
} as const;

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // La caché de verdad está en Rust; esta evita parpadeos al volver.
      staleTime: 60_000,
      gcTime: 30 * 60_000,
      retry: false,
      refetchOnWindowFocus: false,
      networkMode: "always",
    },
    mutations: { networkMode: "always" },
  },
});

export const useSettings = () => useQuery({ queryKey: keys.settings, queryFn: api.settings });
export const useProviders = () => useQuery({ queryKey: keys.providers, queryFn: api.providers });
export const useMyList = () => useQuery({ queryKey: keys.myList, queryFn: api.myList });
export const useHistory = () => useQuery({ queryKey: keys.history, queryFn: api.history });
export const usePins = () => useQuery({ queryKey: keys.pins, queryFn: api.pins });
export const useImportSources = () =>
  useQuery({ queryKey: keys.sources, queryFn: api.importSources });
export const useAddons = () => useQuery({ queryKey: keys.addons, queryFn: api.addons });
export const useCatalog = () => useQuery({ queryKey: keys.catalog, queryFn: api.catalog });
export const useSearches = () => useQuery({ queryKey: keys.searches, queryFn: api.searches });

/** Carpetas que hay que volver a pedir aunque estén guardadas. */
const askAgain = new Set<string>();

/**
 * Al entrar en una carpeta que hizo una pregunta (un buscador), vuelve a
 * hacerla. Al volver atrás no pasa por aquí y se ve lo que había.
 */
export function enterFolder(path: string, fresh = false): void {
  const known = queryClient.getQueryData<DirectoryPage>(keys.browse(path));
  if (!fresh && !known?.interactive) return;
  askAgain.add(path);
  queryClient.removeQueries({ queryKey: keys.browse(path), exact: true });
}

export function useDirectory(providerId: string, path: string, enabled = true) {
  return useQuery({
    queryKey: keys.browse(path),
    queryFn: ({ signal }) => api.browse(providerId, path, askAgain.delete(path), signal),
    enabled,
  });
}

/** Avisa del fallo y devuelve `undefined`; lo que ya se veía se conserva. */
function useAction<Input, Output>(
  action: (input: Input) => Promise<Output>,
  done?: (output: Output, input: Input) => void,
  key: readonly string[] = [],
) {
  const notify = useApp((state) => state.notify);
  return useMutation({
    mutationKey: key,
    mutationFn: action,
    onSuccess: (output, input) => done?.(output, input),
    onError: (error) => {
      const { code, message } = toVelaError(error);
      if (code !== "cancelled") notify(message, "error");
    },
  });
}

export function useRefreshDirectory() {
  const client = useQueryClient();
  return useAction(
    ({ providerId, path }: { providerId: string; path: string }) =>
      api.browse(providerId, path, true),
    (page: DirectoryPage, { path }) => {
      client.setQueryData(keys.browse(path), page);
    },
  );
}

export function useSaveSettings() {
  const client = useQueryClient();
  const action = useAction(api.saveSettings, (saved) => {
    client.setQueryData(keys.settings, saved);
  });
  /** Aplica un cambio parcial sobre los ajustes actuales. */
  return (change: (settings: Settings) => Settings) => {
    const current = client.getQueryData<Settings>(keys.settings);
    if (current) action.mutate(change(current));
  };
}

export function useToggleMyList() {
  const client = useQueryClient();
  const notify = useApp((state) => state.notify);
  return useAction(
    ({ item, present }: { item: MediaItem; present: boolean }) => api.setInMyList(item, present),
    (_, { present }) => {
      notify(present ? "Añadido a Mi lista" : "Quitado de Mi lista");
      void client.invalidateQueries({ queryKey: keys.myList });
    },
  );
}

export function useAddPin() {
  const client = useQueryClient();
  const notify = useApp((state) => state.notify);
  return useAction(
    (pin: { title: string; providerId: string; path: string }) =>
      api.addPin(pin.title, pin.providerId, pin.path),
    () => {
      notify("Fijado en Inicio");
      void client.invalidateQueries({ queryKey: keys.pins });
    },
  );
}

export function useReplacePins() {
  const client = useQueryClient();
  return useAction(
    (pins: Pin[]) => {
      client.setQueryData(keys.pins, pins);
      return api.replacePins(pins);
    },
    () => void client.invalidateQueries({ queryKey: keys.pins }),
  );
}

export function useRemoveHistory() {
  const client = useQueryClient();
  return useAction(api.removeHistory, () => {
    void client.invalidateQueries({ queryKey: keys.history });
  });
}

export function useImportAddons() {
  const client = useQueryClient();
  const notify = useApp((state) => state.notify);
  return useAction(api.importAddons, (ids) => {
    notify(ids.length === 1 ? "Addon listo" : `${ids.length} addons listos`);
    void client.invalidateQueries({ queryKey: keys.providers });
    void client.invalidateQueries({ queryKey: keys.pins });
  });
}

/** Instalar, actualizar, volver atrás o quitar. */
export type AddonChange =
  | { type: "install"; offer: Offer; found: boolean }
  | { type: "update" | "restore"; id: string; name: string }
  | { type: "remove"; id: string; name: string; data: boolean };

const CHANGE = ["addon-change"];
const changedId = (change: AddonChange) => ("offer" in change ? change.offer.id : change.id);

function applyChange(change: AddonChange): Promise<unknown> {
  switch (change.type) {
    case "install":
      return api.installAddon(change.offer.id, change.found);
    case "update":
      return api.updateAddon(change.id);
    case "restore":
      return api.restoreAddon(change.id);
    case "remove":
      return api.removeAddon(change.id, change.data);
  }
}

function changed(change: AddonChange): string {
  switch (change.type) {
    case "install":
      return change.offer.kind === "repository"
        ? "Repositorio añadido. Sus addons están en Explorar"
        : `${change.offer.name} ya está en VELA`;
    case "update":
      return `${change.name} actualizado`;
    case "restore":
      return `${change.name}: versión anterior recuperada`;
    case "remove":
      return `${change.name} quitado de VELA`;
  }
}

export function useChangeAddon() {
  const notify = useApp((state) => state.notify);
  return useAction(applyChange, (_, change) => notify(changed(change)), CHANGE);
}

/** El addon que se está cambiando, aunque se haya pedido en otra pantalla. */
export function useChangingAddon(): string | null {
  const pending = useMutationState({
    filters: { mutationKey: CHANGE, status: "pending" },
    select: (mutation) => changedId(mutation.state.variables as AddonChange),
  });
  return pending[0] ?? null;
}

export const useCheckAddons = () => useAction(api.checkAddons);
export const useLocateAddon = () => useAction(api.locateAddon);
export const useOpenAddonFile = () => useAction(api.openAddonFile);

export const useAddonSettings = () => useAction(api.openAddonSettings);
export const usePlayer = () => useAction(api.player);

export function usePlay() {
  return useAction(
    ({
      item,
      context = null,
      startAt = null,
    }: {
      item: MediaItem;
      context?: MediaItem | null;
      startAt?: number | null;
    }) => api.play(item, context, startAt),
  );
}
