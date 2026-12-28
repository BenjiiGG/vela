import { useCallback } from "react";
import { hasSheet } from "@/services/media";
import { enterFolder, usePlay } from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import type { MediaItem } from "@/types";

/**
 * Qué pasa al elegir un elemento: ficha, carpeta o reproducción.
 *
 * `context` es el título de la ficha en la que está: allí, lo que se puede
 * reproducir es una fuente suya, aunque traiga datos para otra ficha.
 */
export function useOpenItem(context: MediaItem | null = null) {
  const push = useNavigation((state) => state.push);
  const { mutate: play } = usePlay();
  return useCallback(
    (item: MediaItem) => {
      if (context && item.playMode !== "none") {
        play({ item, context });
      } else if (hasSheet(item)) {
        push({ name: "detail", item });
      } else if (item.playMode === "none") {
        enterFolder(item.path);
        push({
          name: "browse",
          providerId: item.providerId,
          path: item.path,
          title: item.title,
        });
      } else {
        play({ item, context });
      }
    },
    [push, play, context],
  );
}
