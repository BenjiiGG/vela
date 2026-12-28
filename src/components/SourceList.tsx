import { Folder, Play } from "lucide-react";
import { describeSource } from "@/services/sources";
import type { MediaItem } from "@/types";

/** Fuentes de un título. Una por línea: lo que importa es comparar sus datos. */
export function SourceList({
  items,
  onOpen,
}: {
  items: readonly MediaItem[];
  onOpen: (item: MediaItem) => void;
}) {
  return (
    <ul className="grid max-w-[64rem] gap-1.5">
      {items.map((item) => {
        const Icon = item.playMode === "none" ? Folder : Play;
        const { name, facts } = describeSource(item.title);
        return (
          <li key={item.id}>
            <button
              type="button"
              data-nav={`grid:${item.id}`}
              onClick={() => onOpen(item)}
              className="flex min-h-14 w-full items-center gap-5 rounded-control bg-panel px-5 py-2.5 text-left transition-colors duration-150 hover:bg-raised focus-visible:bg-raised"
            >
              <Icon className="size-[1.15rem] shrink-0 text-muted" strokeWidth={1.8} aria-hidden />
              <span className="flex flex-wrap items-baseline gap-x-6 gap-y-0.5 leading-snug">
                <span className="font-medium">{name}</span>
                {facts.map((fact, index) => (
                  <span key={index} className="text-[0.9rem] text-muted">{fact}</span>
                ))}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
