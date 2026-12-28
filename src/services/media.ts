import type { HistoryEntry, MediaItem } from "@/types";
import { subject } from "./format";

/** Tiene datos suficientes para merecer una ficha propia. */
export function hasSheet(item: MediaItem): boolean {
  if (item.kind === "movie" || item.kind === "series" || item.kind === "season") return true;
  // Un episodio que es carpeta contiene sus fuentes.
  if (item.kind === "episode") return item.playMode === "none";
  return item.playMode === "none" && (item.year !== null || item.runtimeSeconds !== null);
}

/** Es contenido con imagen propia y no una entrada de menú. */
export const isContent = (item: MediaItem): boolean =>
  item.kind !== "folder" && item.kind !== "video"
    ? true
    : hasSheet(item) || (item.poster?.startsWith("http") ?? false);

/** Un listado se ve como cartelera si la mayoría es contenido. */
export function isGallery(items: readonly MediaItem[]): boolean {
  return items.filter(isContent).length * 2 > items.length;
}

export const artwork = (item: MediaItem): string | null =>
  item.poster ?? item.thumbnail ?? item.backdrop;

/** Vistos a medias, del más reciente al más antiguo. */
export const inProgress = (history: readonly HistoryEntry[]): HistoryEntry[] =>
  history.filter((entry) => !entry.watched);

/** El siguiente episodio de una lista ordenada, saltando los ya vistos. */
export function nextEpisode(
  episodes: readonly MediaItem[],
  history: readonly HistoryEntry[],
): MediaItem | null {
  const watched = new Set(
    history.filter((entry) => entry.watched).map((entry) => subject(entry).id),
  );
  const seen = (item: MediaItem) => item.watched || watched.has(item.id);
  let lastSeen = -1;
  episodes.forEach((episode, index) => {
    if (seen(episode)) lastSeen = index;
  });
  return lastSeen === -1 ? null : (episodes[lastSeen + 1] ?? null);
}
