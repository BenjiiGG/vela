import type { HistoryEntry, MediaItem } from "@/types";

export const item = (patch: Partial<MediaItem>): MediaItem => ({
  id: "x", providerId: "plugin.video.x", kind: "folder", title: "X", path: "plugin://plugin.video.x/",
  playMode: "none", originalTitle: null, showTitle: null, plot: null, year: null,
  runtimeSeconds: null, rating: null, genres: [], directors: [], cast: [], trailer: null,
  season: null, episode: null, poster: null, thumbnail: null, backdrop: null, watched: false,
  resume: null, ...patch,
});

export const entry = (subject: MediaItem, patch: Partial<HistoryEntry> = {}): HistoryEntry => ({
  item: subject, context: null, position: 60, total: 600, watched: false, updatedAt: 0, ...patch,
});
