import { Check, Folder, Play } from "lucide-react";
import { memo } from "react";
import { episodeCode, runtime } from "@/services/format";
import { artwork } from "@/services/media";
import type { MediaItem } from "@/types";
import { Artwork } from "./Artwork";

/** Alto del bloque de texto bajo la imagen, en rem. Lo usa la virtualización. */
export const CAPTION_REM = 3.25;

interface CardProps {
  item: MediaItem;
  nav: string;
  onOpen: (item: MediaItem) => void;
  /** Fracción vista, de 0 a 1. */
  progress?: number;
  caption?: string | null;
}

function secondary(item: MediaItem): string | null {
  if (item.kind === "episode") {
    return [item.showTitle, episodeCode(item)].filter(Boolean).join(", ") || null;
  }
  return item.year === null ? runtime(item.runtimeSeconds) : String(item.year);
}

export const PosterCard = memo(function PosterCard({
  item,
  nav,
  onOpen,
  progress = 0,
  caption,
}: CardProps) {
  const detail = caption ?? secondary(item);
  return (
    <button
      type="button"
      data-nav={nav}
      onClick={() => onOpen(item)}
      className="group block w-full rounded-card text-left focus-visible:outline-offset-4"
    >
      <span className="relative block overflow-hidden rounded-card">
        <Artwork
          source={artwork(item)}
          title={item.title}
          className="aspect-2/3 w-full transition-transform duration-200 ease-out-soft group-hover:scale-[1.03] group-focus-visible:scale-[1.03]"
        />
        {item.watched && (
          <span className="absolute top-2 right-2 grid size-6 place-items-center rounded-full bg-night/80">
            <Check className="size-3.5 text-accent" strokeWidth={3} aria-label="Visto" />
          </span>
        )}
        {progress > 0 && <ProgressLine value={progress} />}
      </span>
      <span className="mt-2.5 block truncate text-[0.9rem] leading-tight font-medium">
        {item.title}
      </span>
      {detail && (
        <span className="mt-1 block truncate text-[0.8rem] leading-tight text-muted">{detail}</span>
      )}
    </button>
  );
});

/** Entrada de menú: carpetas, enlaces y acciones de los addons. */
export const EntryRow = memo(function EntryRow({ item, nav, onOpen }: CardProps) {
  const Icon = item.playMode === "none" ? Folder : Play;
  return (
    <button
      type="button"
      data-nav={nav}
      onClick={() => onOpen(item)}
      className="flex h-full w-full items-center gap-3.5 rounded-control bg-panel px-3 text-left transition-colors duration-150 hover:bg-raised focus-visible:bg-raised"
    >
      {item.thumbnail ? (
        <Artwork
          source={item.thumbnail}
          fit="contain"
          className="size-9 shrink-0 rounded-[0.375rem] bg-transparent"
        />
      ) : (
        <span className="grid size-9 shrink-0 place-items-center">
          <Icon className="size-[1.15rem] text-muted" strokeWidth={1.8} aria-hidden />
        </span>
      )}
      <span className="line-clamp-2 text-[0.9rem] leading-snug font-medium">{item.title}</span>
    </button>
  );
});

export function ProgressLine({ value }: { value: number }) {
  return (
    <span className="absolute inset-x-0 bottom-0 h-1 bg-night/70">
      <span
        className="block h-full bg-accent"
        style={{ width: `${Math.round(Math.min(1, value) * 100)}%` }}
      />
    </span>
  );
}
