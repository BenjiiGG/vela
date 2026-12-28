import { Star } from "lucide-react";
import type { ReactNode } from "react";
import { facts, rating } from "@/services/format";
import type { MediaItem } from "@/types";
import { Artwork } from "./Artwork";

/** Cabecera panorámica con el corte de vela. La usan Inicio y las fichas. */
export function Hero({
  item,
  heading: Heading = "h2",
  children,
  poster = false,
}: {
  item: MediaItem;
  heading?: "h1" | "h2";
  children?: ReactNode;
  poster?: boolean;
}) {
  const image = item.backdrop ?? item.thumbnail ?? item.poster;
  const details = facts(item);
  return (
    <section
      className={`relative -mx-(--gutter) -mt-(--page-top) flex items-end overflow-hidden px-(--gutter) pb-10 ${image ? "min-h-[29rem] pt-24" : "pt-14"}`}
    >
      {image && (
        // El mínimo en rem evita que la curva pise el texto en ventanas estrechas.
        <div
          className={`absolute inset-y-0 right-0 ${poster ? "left-[max(40%,43rem)]" : "left-[max(36%,31rem)]"}`}
        >
          <div className="sail size-full">
            <Artwork source={image} eager className="size-full bg-transparent" />
          </div>
          <div className="absolute inset-x-0 bottom-0 h-2/5 bg-linear-to-t from-night to-transparent" />
        </div>
      )}
      <div className="relative flex w-full items-end gap-8">
        {poster && item.poster && (
          <Artwork
            source={item.poster}
            eager
            className="hidden aspect-2/3 w-44 shrink-0 rounded-card shadow-[0_1rem_3rem_rgb(0_0_0/0.45)] lg:block"
          />
        )}
        <div className={`w-full ${poster ? "max-w-[30rem]" : "max-w-[34rem]"}`}>
          {item.showTitle && item.showTitle !== item.title && (
            <p className="mb-1.5 text-[1.05rem] font-medium text-muted">{item.showTitle}</p>
          )}
          <Heading className="-mb-[0.14em] line-clamp-3 pb-[0.14em] text-[clamp(2.25rem,4.2vw,3.5rem)] leading-[1.04] font-semibold tracking-[-0.035em] text-balance">
            {item.title}
          </Heading>
          {item.originalTitle && <p className="mt-2 text-muted">{item.originalTitle}</p>}
          {(details.length > 0 || item.rating !== null) && (
            <ul className="mt-4 flex flex-wrap items-center gap-x-5 gap-y-1 text-[0.95rem]">
              {item.rating !== null && (
                <li className="flex items-center gap-1.5 font-medium">
                  <Star className="size-4 fill-accent text-accent" aria-label="Puntuación" />
                  {rating(item.rating)}
                </li>
              )}
              {details.map((fact) => (
                <li key={fact} className="text-ink/80">{fact}</li>
              ))}
            </ul>
          )}
          {item.plot && (
            <p
              className={`mt-4 leading-relaxed text-pretty text-ink/75 ${poster ? "line-clamp-8" : "line-clamp-4"}`}
            >
              {item.plot}
            </p>
          )}
          {children && <div className="mt-7 flex flex-wrap items-center gap-3">{children}</div>}
        </div>
      </div>
    </section>
  );
}
