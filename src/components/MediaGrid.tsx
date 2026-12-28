import { useVirtualizer } from "@tanstack/react-virtual";
import { useLayoutEffect, useRef, useState } from "react";
import { useWidth } from "@/hooks/useWidth";
import { isGallery } from "@/services/media";
import { SCROLLER, useVisit } from "@/stores/navigation";
import type { MediaItem } from "@/types";
import { CAPTION_REM, EntryRow, PosterCard } from "./MediaCard";

/** Medidas en rem de cada tipo de cuadrícula. */
const GALLERY = { gap: 1.125, rowGap: 1.5 };
const MENU = { min: 17, gap: 0.625, rowGap: 0.625, height: 3.75 };

/** Cuadrícula virtualizada: cartelera para contenido, lista para menús. */
export function MediaGrid({
  items,
  onOpen,
  id = "grid",
}: {
  items: readonly MediaItem[];
  onOpen: (item: MediaItem) => void;
  id?: string;
}) {
  const container = useRef<HTMLDivElement>(null);
  const { width, rem } = useWidth(container);
  const { scroll } = useVisit();
  const [offset, setOffset] = useState(0);
  const gallery = isGallery(items);
  const layout = gallery ? GALLERY : MENU;
  const card =
    Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--card")) || 11.5;
  const minimum = (gallery ? card : MENU.min) * rem;
  const gap = layout.gap * rem;
  const columns = Math.max(1, Math.floor((width + gap) / (minimum + gap)));
  const cell = (width - gap * (columns - 1)) / columns;
  const height = gallery ? cell * 1.5 + CAPTION_REM * rem : MENU.height * rem;

  useLayoutEffect(() => {
    const scroller = document.getElementById(SCROLLER);
    if (!container.current || !scroller) return;
    setOffset(
      container.current.getBoundingClientRect().top -
        scroller.getBoundingClientRect().top +
        scroller.scrollTop,
    );
  }, [width]);

  // eslint-disable-next-line react-hooks/incompatible-library
  const virtual = useVirtualizer({
    count: width === 0 ? 0 : Math.ceil(items.length / columns),
    getScrollElement: () => document.getElementById(SCROLLER),
    estimateSize: () => height,
    gap: layout.rowGap * rem,
    overscan: gallery ? 2 : 8,
    scrollMargin: offset,
    initialOffset: scroll,
  });
  useLayoutEffect(() => virtual.measure(), [virtual, height]);

  return (
    <div ref={container} className="relative" style={{ height: virtual.getTotalSize() }}>
      {virtual.getVirtualItems().map((row) => (
        <div
          key={row.key}
          className="absolute inset-x-0 top-0 grid"
          style={{
            height,
            gap,
            gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
            transform: `translateY(${row.start - offset}px)`,
          }}
        >
          {items.slice(row.index * columns, (row.index + 1) * columns).map((item) => {
            const Card = gallery ? PosterCard : EntryRow;
            return <Card key={item.id} item={item} nav={`${id}:${item.id}`} onOpen={onOpen} />;
          })}
        </div>
      ))}
    </div>
  );
}

export function GridSkeleton() {
  return (
    <div
      aria-busy
      aria-label="Cargando"
      className="grid grid-cols-[repeat(auto-fill,minmax(17rem,1fr))] gap-2.5"
    >
      {Array.from({ length: 18 }, (_, index) => (
        <div key={index} className="skeleton h-15 rounded-control" />
      ))}
    </div>
  );
}
