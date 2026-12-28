import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { api } from "@/services/api";
import { backend } from "@/services/backend";
import { enterFolder, keys } from "@/services/queries";
import { useApp } from "@/stores/app";
import { useNavigation } from "@/stores/navigation";
import type { ProviderInfo, VelaEvent } from "@/types";

/** Carpeta del addon que se está viendo, si es una. */
function visibleFolder(): { providerId: string; path: string } | null {
  const route = useNavigation.getState().stack.at(-1)?.route;
  if (route?.name === "browse") return route;
  return route?.name === "detail" && route.item.playMode === "none" ? route.item : null;
}

/** Aplica a la interfaz lo que va contando el núcleo. */
export function useVelaEvents(): void {
  const client = useQueryClient();
  useEffect(() => {
    const app = useApp.getState();
    const refresh = (queryKey: readonly unknown[]) => void client.invalidateQueries({ queryKey });
    const navigate = (path: string, replace: boolean) => {
      const providerId = /^plugin:\/\/([^/?]+)/.exec(path)?.[1];
      const provider = client
        .getQueryData<ProviderInfo[]>(keys.providers)
        ?.find(({ id }) => id === providerId);
      if (!provider) return;
      const { push, replace: change } = useNavigation.getState();
      enterFolder(path, true);
      (replace ? change : push)({
        name: "browse",
        providerId: provider.id,
        path,
        title: provider.name,
      });
    };
    const onEvent = (event: VelaEvent) => {
      switch (event.type) {
        case "providersChanged":
          refresh(keys.providers);
          break;
        case "addonsChanged":
          refresh(keys.addons);
          refresh(keys.catalog);
          refresh(keys.pins);
          break;
        case "directoryUpdated":
          refresh(keys.browse(event.path));
          break;
        case "dialog":
          app.addDialog(event.dialog);
          break;
        case "dialogClosed":
          app.removeDialog(event.id);
          break;
        case "progress":
          app.setProgress(event);
          break;
        case "progressClosed":
          app.removeProgress(event.id);
          break;
        case "toast": {
          const text = [event.title, event.text].filter(Boolean).join(": ");
          if (text) app.notify(text, event.error ? "error" : "info");
          break;
        }
        case "navigate":
          navigate(event.path, event.replace);
          break;
        case "refresh": {
          const folder = visibleFolder();
          if (!folder) break;
          void api.browse(folder.providerId, folder.path, true).then(
            (page) => client.setQueryData(keys.browse(folder.path), page),
            () => undefined,
          );
          break;
        }
        case "playback": {
          const previous = useApp.getState().playback.error;
          app.setPlayback(event.state);
          if (event.state.error !== null && event.state.error !== previous) {
            app.notify(event.state.error, "error");
          }
          break;
        }
        case "playbackStarted":
          app.setVideoOpen(true);
          break;
        case "playbackFinished":
          app.setVideoOpen(false);
          break;
        case "historyChanged":
          refresh(keys.history);
          break;
      }
    };
    let stop: (() => void) | undefined;
    let cancelled = false;
    void backend.listen(onEvent).then((unlisten) => {
      if (cancelled) {
        unlisten();
        return;
      }
      stop = unlisten;
      // Lo ocurrido antes de empezar a escuchar.
      refresh(keys.providers);
      refresh(keys.addons);
      void api.playback().then(app.setPlayback, () => undefined);
      void api.dialogs().then(
        (dialogs) => dialogs.forEach(app.addDialog),
        () => undefined,
      );
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [client]);
}
