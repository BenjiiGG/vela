import { useQuery } from "@tanstack/react-query";
import { Search } from "lucide-react";
import { useEffect, useRef } from "react";
import { ProviderTile } from "@/components/AddonTile";
import { MediaGrid } from "@/components/MediaGrid";
import { Button, Message } from "@/components/ui";
import { useDebounced } from "@/hooks/useDebounced";
import { useOpenItem } from "@/hooks/useOpenItem";
import { api } from "@/services/api";
import { queryClient, keys, useProviders, useSearches } from "@/services/queries";
import { useApp } from "@/stores/app";
import type { MediaItem, ProviderInfo } from "@/types";

const MIN_LENGTH = 2;

export function SearchPage() {
  const text = useApp((state) => state.searchText);
  const setText = useApp((state) => state.setSearchText);
  const query = useDebounced(text.trim(), 300);
  const input = useRef<HTMLInputElement>(null);
  const { data: providers = [] } = useProviders();
  const enabled = query.length >= MIN_LENGTH;
  const usable = providers.filter((provider) => provider.enabled);
  const searchable = usable.filter((provider) => provider.capabilities.search);
  const manual = usable.filter((provider) => !provider.capabilities.search);
  useEffect(() => input.current?.focus(), []);
  return (
    <>
      <h1 className="sr-only">Buscar</h1>
      <label className="mb-9 flex h-14 max-w-[44rem] items-center gap-4 rounded-card bg-panel px-5 focus-within:bg-raised has-focus-visible:outline-3 has-focus-visible:outline-accent">
        <Search className="size-5 shrink-0 text-muted" aria-hidden />
        <input
          ref={input}
          type="search"
          data-nav="search:input"
          aria-label="Buscar"
          placeholder="Película, serie o episodio"
          value={text}
          onChange={(event) => setText(event.target.value)}
          className="h-full flex-1 bg-transparent text-lg outline-none placeholder:text-muted [&::-webkit-search-cancel-button]:hidden"
        />
      </label>
      {enabled ? (
        <div className="flex flex-col gap-10">
          <Results key="cache" query={query} provider={null} />
          {searchable.map((provider) => (
            <Results key={provider.id} query={query} provider={provider} />
          ))}
          {manual.length > 0 && (
            <section>
              <h2 className="text-lg font-semibold tracking-tight">Buscar dentro del addon</h2>
              <p className="mt-1 mb-4 max-w-[40rem] text-[0.9rem] leading-relaxed text-muted">
                Estos addons no permiten buscar desde fuera. Ábrelos para usar lo que ofrezcan.
              </p>
              <div className="grid max-w-[60rem] grid-cols-[repeat(auto-fill,minmax(17rem,1fr))] gap-3">
                {manual.map((provider) => (
                  <ProviderTile key={provider.id} provider={provider} />
                ))}
              </div>
            </section>
          )}
        </div>
      ) : (
        <Recent onPick={setText} />
      )}
    </>
  );
}

function Results({ query, provider }: { query: string; provider: ProviderInfo | null }) {
  const open = useOpenItem();
  const { data, isPending, isError } = useQuery({
    queryKey: ["search", provider?.id ?? "cache", query],
    queryFn: () => api.search(query, provider?.id ?? null),
  });
  const title = provider?.name ?? "Lo que ya has visto";
  const choose = (item: MediaItem) => {
    void api.rememberSearch(query).then(
      () => queryClient.invalidateQueries({ queryKey: keys.searches }),
      () => undefined,
    );
    open(item);
  };
  return (
    <section>
      <h2 className="mb-4 text-lg font-semibold tracking-tight">{title}</h2>
      {isPending ? (
        <div className="skeleton h-15 max-w-[30rem] rounded-control" aria-busy />
      ) : isError ? (
        <p className="text-muted">La búsqueda aquí no ha funcionado. Prueba otra vez dentro de un momento.</p>
      ) : data.length === 0 ? (
        <p className="text-muted">Nada que coincida con «{query}».</p>
      ) : (
        <MediaGrid id={`search-${provider?.id ?? "cache"}`} items={data} onOpen={choose} />
      )}
    </section>
  );
}

function Recent({ onPick }: { onPick: (query: string) => void }) {
  const { data: searches = [] } = useSearches();
  if (searches.length === 0) {
    return (
      <Message title="Busca en todo a la vez">
        Los resultados salen según llegan: primero lo que ya has visto y después lo de cada addon.
      </Message>
    );
  }
  const clear = () =>
    void api.clearSearches().then(
      () => queryClient.invalidateQueries({ queryKey: keys.searches }),
      () => undefined,
    );
  return (
    <section>
      <div className="mb-3 flex items-center gap-3">
        <h2 className="text-lg font-semibold tracking-tight">Búsquedas recientes</h2>
        <Button nav="recent:clear" tone="quiet" onClick={clear}>Borrar</Button>
      </div>
      <ul className="flex max-w-[44rem] flex-wrap gap-2">
        {searches.map((search) => (
          <li key={search}>
            <Button nav={`recent:${search}`} onClick={() => onPick(search)}>{search}</Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
