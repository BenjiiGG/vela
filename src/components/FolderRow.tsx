import { useEffect, useRef, useState } from "react";
import { useOpenItem } from "@/hooks/useOpenItem";
import { useDirectory } from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import { MediaRow, RowSkeleton } from "./MediaRow";
import { Button } from "./ui";

export const ROW_LIMIT = 40;

export interface FolderRowSource {
  id: string;
  title: string;
  providerId: string;
  path: string;
}

/** Fila con una carpeta de un addon. No la pide hasta que está a punto de verse. */
export function FolderRow({ folder, eager }: { folder: FolderRowSource; eager: boolean }) {
  const { id, title, providerId, path } = folder;
  const anchor = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(eager);
  const push = useNavigation((state) => state.push);
  const open = useOpenItem();
  const { data, isError, refetch } = useDirectory(providerId, path, near);
  useEffect(() => {
    const element = anchor.current;
    if (near || !element) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setNear(true);
      },
      { rootMargin: "300px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [near]);
  return (
    <div ref={anchor}>
      {data ? (
        data.items.length > 0 && (
          <MediaRow
            id={`row-${id}`}
            title={title}
            entries={data.items.slice(0, ROW_LIMIT).map((item) => ({ item }))}
            onOpen={open}
            onMore={() => push({ name: "browse", providerId, path, title })}
          />
        )
      ) : isError ? (
        <section className="flex flex-wrap items-center gap-4">
          <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
          <p className="text-[0.9rem] text-muted">Esta sección no se ha podido cargar.</p>
          <Button nav={`row-${id}:retry`} tone="quiet" onClick={() => void refetch()}>
            Reintentar
          </Button>
        </section>
      ) : (
        <RowSkeleton title={title} />
      )}
    </div>
  );
}
