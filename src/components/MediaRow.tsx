import { useVirtualizer } from "@tanstack/react-virtual";
import { ChevronRight } from "lucide-react";
import { useRef } from "react";
import { useWidth } from "@/hooks/useWidth";
import type { MediaItem } from "@/types";
import { CAPTION_REM, PosterCard } from "./MediaCard";

const GAP_REM = 1.125;

export interface RowEntry {
  item: MediaItem;
  progress?: number;
  caption?: string | null;
}

const cardRem = () =>
  Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--card")) || 11.5;

/** Fila horizontal. Solo monta las tarjetas que se ven y las contiguas. */
export function MediaRow({
  id,
  title,
  entries,
  onOpen,
  onMore,
}: {
  id: string;
  title: string;
  entries: readonly RowEntry[];
  onOpen: (item: MediaItem) => void;
  onMore?: () => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const { rem } = useWidth(scroller);
  const card = cardRem() * rem;
  // El compilador de React no puede memorizar lo que devuelve esta librería.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtual = useVirtualizer({
    horizontal: true,
    count: entries.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => card,
    gap: GAP_REM * rem,
    overscan: 3,
    getItemKey: (index) => entries[index]?.item.id ?? index,
  });
  return (
    <section aria-label={title}>
      <RowTitle id={id} title={title} {...(onMore && { onMore })} />
      <div
        ref={scroller}
        // El margen negativo deja sitio al contorno de foco sin recortarlo.
        className="no-scrollbar -mx-2 overflow-x-auto px-2 py-2"
      >
        <div
          className="relative"
          style={{
            width: virtual.getTotalSize(),
            height: card * 1.5 + CAPTION_REM * rem,
          }}
        >
          {virtual.getVirtualItems().map((slot) => {
            const entry = entries[slot.index];
            if (!entry) return null;
            return (
              <div
                key={slot.key}
                className="absolute top-0 left-0"
                style={{ width: card, transform: `translateX(${slot.start}px)` }}
              >
                <PosterCard
                  item={entry.item}
                  nav={`${id}:${entry.item.id}`}
                  onOpen={onOpen}
                  {...(entry.progress !== undefined && { progress: entry.progress })}
                  {...(entry.caption !== undefined && { caption: entry.caption })}
                />
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

export function RowTitle({
  id,
  title,
  onMore,
}: {
  id: string;
  title: string;
  onMore?: () => void;
}) {
  if (!onMore) return <h2 className="mb-2 text-lg font-semibold tracking-tight">{title}</h2>;
  return (
    <h2 className="mb-2">
      <button
        type="button"
        data-nav={`${id}:more`}
        onClick={onMore}
        className="group -mx-1.5 inline-flex items-center gap-1 rounded-control px-1.5 text-lg font-semibold tracking-tight"
      >
        {title}
        <ChevronRight
          className="size-[1.15rem] text-muted transition-transform duration-150 group-hover:translate-x-0.5"
          aria-hidden
        />
      </button>
    </h2>
  );
}

export function RowSkeleton({ title }: { title: string }) {
  return (
    <section aria-label={title} aria-busy>
      <RowTitle id="" title={title} />
      <div className="flex gap-[1.125rem] overflow-hidden py-2">
        {Array.from({ length: 12 }, (_, index) => (
          <div
            key={index}
            className="skeleton aspect-2/3 w-(--card) shrink-0 rounded-card"
            style={{ marginBottom: `${CAPTION_REM}rem` }}
          />
        ))}
      </div>
    </section>
  );
}
