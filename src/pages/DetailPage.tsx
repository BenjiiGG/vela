import { Bookmark, BookmarkCheck, Check, ListVideo, Play, RotateCcw } from "lucide-react";
import { useState } from "react";
import { Artwork } from "@/components/Artwork";
import { DirectoryError } from "@/components/DirectoryError";
import { Hero } from "@/components/Hero";
import { ProgressLine } from "@/components/MediaCard";
import { GridSkeleton, MediaGrid } from "@/components/MediaGrid";
import { SourceList } from "@/components/SourceList";
import { Button, Message } from "@/components/ui";
import { useOpenItem } from "@/hooks/useOpenItem";
import { focusById } from "@/services/focus";
import { clock, episodeCode, progress, runtime, subject } from "@/services/format";
import { nextEpisode } from "@/services/media";
import {
  useDirectory,
  useHistory,
  useMyList,
  usePlay,
  useToggleMyList,
} from "@/services/queries";
import type { HistoryEntry, MediaItem } from "@/types";

export function DetailPage({ item }: { item: MediaItem }) {
  const isFolder = item.playMode === "none";
  const { data, error, refetch } = useDirectory(item.providerId, item.path, isFolder);
  const { data: history = [] } = useHistory();
  const { data: list } = useMyList();
  const { mutate: toggle } = useToggleMyList();
  const { mutate: play } = usePlay();
  const saved = list?.some((candidate) => candidate.id === item.id) ?? false;
  const entry = history.find((candidate) => subject(candidate).id === item.id && !candidate.watched);
  const children = data?.items ?? [];
  const firstSource = children.find((child) => child.kind !== "episode" && child.kind !== "season");
  return (
    <>
      <Hero item={item} heading="h1" poster>
        {entry && (
          <Button
            nav="detail:continue"
            tone="primary"
            icon={Play}
            onClick={() =>
              play({ item: entry.item, context: entry.context, startAt: entry.position })
            }
          >
            Continuar en {clock(entry.position)}
          </Button>
        )}
        {!isFolder && (
          <Button
            nav="detail:play"
            tone={entry ? "secondary" : "primary"}
            icon={entry ? RotateCcw : Play}
            onClick={() => play({ item, startAt: entry ? null : (item.resume?.position ?? null) })}
          >
            {entry ? "Desde el principio" : "Reproducir"}
          </Button>
        )}
        {firstSource && (
          <Button
            nav="detail:sources"
            tone={entry ? "secondary" : "primary"}
            icon={ListVideo}
            onClick={() => focusById(`grid:${firstSource.id}`)}
          >
            Elegir fuente
          </Button>
        )}
        <Button
          nav="detail:list"
          icon={saved ? BookmarkCheck : Bookmark}
          onClick={() => toggle({ item, present: !saved })}
        >
          {saved ? "En mi lista" : "Añadir a mi lista"}
        </Button>
      </Hero>
      {isFolder && (
        <div className="mt-6">
          {data ? (
            <Contents parent={item} items={children} history={history} />
          ) : error ? (
            <DirectoryError error={error} onRetry={() => void refetch()} />
          ) : (
            <GridSkeleton />
          )}
        </div>
      )}
      <Credits item={item} />
    </>
  );
}

/** Temporadas, episodios o fuentes: depende de lo que devuelva el addon. */
function Contents({
  parent,
  items,
  history,
}: {
  parent: MediaItem;
  items: readonly MediaItem[];
  history: readonly HistoryEntry[];
}) {
  const open = useOpenItem(parent);
  const seasons = items.filter((item) => item.kind === "season");
  const episodes = items.filter((item) => item.kind === "episode");
  if (items.length === 0) {
    return (
      <Message title="No hay fuentes disponibles">
        El addon no ha devuelto ningún enlace para este título. Prueba más tarde o búscalo en otra
        sección.
      </Message>
    );
  }
  if (seasons.length > 0) return <Seasons seasons={seasons} history={history} />;
  if (episodes.length > 0) return <Episodes episodes={episodes} history={history} />;
  return (
    <>
      <h2 className="mb-4 text-lg font-semibold tracking-tight">Fuentes</h2>
      {items.some((item) => item.playMode !== "none") ? (
        <SourceList items={items} onOpen={open} />
      ) : (
        <MediaGrid items={items} onOpen={open} />
      )}
    </>
  );
}

function Seasons({
  seasons,
  history,
}: {
  seasons: readonly MediaItem[];
  history: readonly HistoryEntry[];
}) {
  const first = seasons.find((season) => !season.watched) ?? seasons[0];
  const [selectedId, setSelectedId] = useState(first?.id);
  const selected = seasons.find((season) => season.id === selectedId) ?? first;
  if (!selected) return null;
  return (
    <>
      <div role="tablist" aria-label="Temporadas" className="mb-5 flex flex-wrap gap-2">
        {seasons.map((season) => (
          <button
            key={season.id}
            type="button"
            role="tab"
            aria-selected={season.id === selected.id}
            data-nav={`season:${season.id}`}
            onClick={() => setSelectedId(season.id)}
            className={`h-10 rounded-control px-4 text-[0.92rem] font-medium transition-colors duration-150 ${season.id === selected.id ? "bg-ink text-night" : "bg-panel text-muted hover:text-ink"}`}
          >
            {season.title}
          </button>
        ))}
      </div>
      <SeasonEpisodes key={selected.id} season={selected} history={history} />
    </>
  );
}

function SeasonEpisodes({
  season,
  history,
}: {
  season: MediaItem;
  history: readonly HistoryEntry[];
}) {
  const { data, error, refetch } = useDirectory(season.providerId, season.path);
  if (data) return <Episodes episodes={data.items} history={history} />;
  if (error) return <DirectoryError error={error} onRetry={() => void refetch()} />;
  return <GridSkeleton />;
}

function Episodes({
  episodes,
  history,
}: {
  episodes: readonly MediaItem[];
  history: readonly HistoryEntry[];
}) {
  const open = useOpenItem();
  const next = nextEpisode(episodes, history);
  return (
    <ol className="grid gap-2">
      {episodes.map((episode) => {
        const entry = history.find((candidate) => subject(candidate).id === episode.id);
        const watched = episode.watched || (entry?.watched ?? false);
        const length = runtime(episode.runtimeSeconds);
        return (
          <li key={episode.id}>
            <button
              type="button"
              data-nav={`episode:${episode.id}`}
              onClick={() => open(episode)}
              className="flex w-full items-center gap-5 rounded-card p-2.5 text-left transition-colors duration-150 hover:bg-panel focus-visible:bg-panel"
            >
              <span className="relative shrink-0 overflow-hidden rounded-control">
                <Artwork
                  source={episode.thumbnail ?? episode.backdrop}
                  title={episodeCode(episode) ?? ""}
                  className="aspect-video w-48"
                />
                {entry && !entry.watched && <ProgressLine value={progress(entry)} />}
              </span>
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline gap-3">
                  <span className="truncate font-medium">{episode.title}</span>
                  {episode === next && (
                    <span className="shrink-0 text-[0.85rem] font-medium text-accent">Siguiente</span>
                  )}
                </span>
                {(length ?? episodeCode(episode)) && (
                  <span className="mt-0.5 flex gap-4 text-[0.85rem] text-muted">
                    <span>{episodeCode(episode)}</span>
                    {length && <span>{length}</span>}
                  </span>
                )}
                {episode.plot && (
                  <span className="mt-1.5 line-clamp-2 max-w-[48rem] text-[0.88rem] leading-relaxed text-muted">
                    {episode.plot}
                  </span>
                )}
              </span>
              {watched && (
                <Check className="mr-3 size-5 shrink-0 text-accent" strokeWidth={2.4} aria-label="Visto" />
              )}
            </button>
          </li>
        );
      })}
    </ol>
  );
}

function Credits({ item }: { item: MediaItem }) {
  if (item.directors.length === 0 && item.cast.length === 0) return null;
  return (
    <section className="mt-12 max-w-[60rem]" aria-label="Reparto y dirección">
      {item.directors.length > 0 && (
        <p className="leading-relaxed">
          <span className="text-muted">Dirección: </span>
          {item.directors.join(", ")}
        </p>
      )}
      {item.cast.length > 0 && (
        <p className="mt-2 leading-relaxed text-pretty">
          <span className="text-muted">Reparto: </span>
          {item.cast.map((member) => member.name).join(", ")}
        </p>
      )}
    </section>
  );
}
