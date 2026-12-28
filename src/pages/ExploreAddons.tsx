import { Search } from "lucide-react";
import { useDeferredValue, useMemo, useState } from "react";
import { OfferPanel } from "@/components/AddonPanels";
import { AddonTile } from "@/components/AddonTile";
import { Message } from "@/components/ui";
import { plain } from "@/services/format";
import { useCatalog, useChangingAddon } from "@/services/queries";
import type { Offer } from "@/types";

/** Los addons de vídeo de todos los repositorios. */
export function ExploreAddons() {
  const { data: catalog, isPending } = useCatalog();
  const [text, setText] = useState("");
  const query = plain(useDeferredValue(text).trim());
  const [chosen, setChosen] = useState<Offer | null>(null);
  const changing = useChangingAddon();
  const searchable = useMemo(
    () =>
      (catalog?.offers ?? []).map((offer) => ({
        offer,
        text: plain([offer.name, offer.author, offer.summary, offer.id].filter(Boolean).join(" ")),
      })),
    [catalog],
  );
  const offers = searchable.filter((entry) => entry.text.includes(query)).map(({ offer }) => offer);
  const status = (offer: Offer) => {
    if (offer.id === changing) return "Instalando";
    if (offer.installed === null) return offer.summary ?? `Versión ${offer.version}`;
    return offer.installed === offer.version ? "Ya lo tienes" : `Tienes la ${offer.installed}`;
  };
  return (
    <>
      <label className="mb-6 flex h-12 max-w-[36rem] items-center gap-4 rounded-card bg-panel px-5 focus-within:bg-raised has-focus-visible:outline-3 has-focus-visible:outline-accent">
        <Search className="size-5 shrink-0 text-muted" aria-hidden />
        <input
          type="search"
          data-nav="explore:input"
          aria-label="Buscar addons"
          placeholder="RTVE, documentales, Archive.org…"
          value={text}
          onChange={(event) => setText(event.target.value)}
          className="h-full flex-1 bg-transparent outline-none placeholder:text-muted [&::-webkit-search-cancel-button]:hidden"
        />
      </label>
      {isPending && (
        <div aria-busy>
          <p role="status" className="mb-4 text-muted">
            Leyendo los repositorios. La primera vez tarda unos segundos.
          </p>
          <div className="skeleton h-22 max-w-[30rem] rounded-card" />
        </div>
      )}
      {catalog && catalog.failed.length > 0 && (
        <p role="alert" className="mb-5 max-w-[44rem] text-[0.92rem] leading-relaxed text-muted">
          No ha respondido: {catalog.failed.join(", ")}. Lo suyo no aparece aquí; prueba más tarde.
        </p>
      )}
      {catalog && offers.length === 0 && (
        <Message title={query ? `Nada que coincida con «${text.trim()}»` : "No hay addons que enseñar"}>
          {query
            ? "Si sabes quién lo publica, añade su dirección en Repositorios."
            : "Comprueba la conexión a internet y vuelve a entrar."}
        </Message>
      )}
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(20rem,1fr))] gap-3">
        {offers.map((offer) => (
          <li key={offer.id} className="[contain-intrinsic-size:auto_5.5rem] [content-visibility:auto]">
            <AddonTile
              nav={`offer:${offer.id}`}
              icon={offer.icon}
              name={offer.name}
              onClick={() => setChosen(offer)}
            >
              {status(offer)}
            </AddonTile>
          </li>
        ))}
      </ul>
      {chosen && <OfferPanel offer={chosen} onClose={() => setChosen(null)} />}
    </>
  );
}
