import type { HistoryEntry, MediaItem } from "@/types";

export function runtime(seconds: number | null): string | null {
  if (seconds === null || seconds < 60) return null;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const rest = minutes % 60;
  return rest === 0 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / 60)} h ${rest} min`;
}

export function clock(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const pad = (value: number) => String(value).padStart(2, "0");
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  return hours > 0
    ? `${hours}:${pad(minutes)}:${pad(total % 60)}`
    : `${minutes}:${pad(total % 60)}`;
}

export function episodeCode(item: MediaItem): string | null {
  if (item.episode === null) return null;
  return item.season === null ? `Episodio ${item.episode}` : `T${item.season} E${item.episode}`;
}

/** Los datos cortos que acompañan a un título, en orden de utilidad. */
export function facts(item: MediaItem): string[] {
  return [
    item.kind === "episode" ? episodeCode(item) : null,
    item.year === null ? null : String(item.year),
    runtime(item.runtimeSeconds),
    item.genres.slice(0, 3).join(", ") || null,
  ].filter((fact): fact is string => fact !== null);
}

/** Sin tildes ni mayúsculas, para comparar lo que se escribe. */
export const plain = (text: string): string =>
  text.normalize("NFD").replace(/\p{Mn}/gu, "").toLowerCase();

export function rating(value: number): string {
  return value.toLocaleString("es-ES", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

export function bytes(value: number): string {
  const megabytes = value / (1024 * 1024);
  return megabytes >= 1024
    ? `${(megabytes / 1024).toLocaleString("es-ES", { maximumFractionDigits: 1 })} GB`
    : `${Math.round(megabytes)} MB`;
}

export function ago(timestamp: number, now = Date.now()): string {
  const minutes = Math.round((now - timestamp) / 60_000);
  const format = new Intl.RelativeTimeFormat("es-ES", { numeric: "auto" });
  if (minutes < 1) return "ahora mismo";
  if (minutes < 60) return format.format(-minutes, "minute");
  if (minutes < 60 * 24) return format.format(-Math.round(minutes / 60), "hour");
  return format.format(-Math.round(minutes / (60 * 24)), "day");
}

/** Lo que se enseña de una entrada: la ficha si la hay; si no, el vídeo. */
export const subject = (entry: HistoryEntry): MediaItem => entry.context ?? entry.item;

export const progress = (entry: HistoryEntry): number =>
  entry.total > 0 ? Math.min(1, entry.position / entry.total) : 0;
