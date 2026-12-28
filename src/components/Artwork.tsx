import { useState } from "react";
import { backend } from "@/services/backend";

/**
 * Imagen con aparición progresiva. Si no hay o no carga, enseña el título,
 * que siempre dice más que un icono roto.
 */
export function Artwork({
  source,
  title,
  className = "",
  fit = "cover",
  eager = false,
}: {
  source: string | null;
  title?: string;
  className?: string;
  fit?: "cover" | "contain";
  eager?: boolean;
}) {
  const [loaded, setLoaded] = useState<{ source: string | null; ok: boolean } | null>(null);
  const current = loaded?.source === source ? loaded : null;
  const failed = source === null || current?.ok === false;
  return (
    <div className={`overflow-hidden bg-panel ${className}`}>
      {failed ? (
        title && (
          <span className="flex size-full items-end p-3 text-left text-[0.95rem] leading-snug font-medium text-balance text-muted">
            <span className="line-clamp-4">{title}</span>
          </span>
        )
      ) : (
        <img
          key={source}
          src={backend.imageUrl(source)}
          alt=""
          draggable={false}
          decoding="async"
          loading={eager ? "eager" : "lazy"}
          onLoad={() => setLoaded({ source, ok: true })}
          onError={() => setLoaded({ source, ok: false })}
          className={`size-full transition-opacity duration-250 ${fit === "cover" ? "object-cover" : "object-contain"} ${current?.ok ? "opacity-100" : "opacity-0"}`}
        />
      )}
    </div>
  );
}
