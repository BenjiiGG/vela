import { Bookmark, BookmarkCheck, Info, Play } from "lucide-react";
import { ProviderTile } from "@/components/AddonTile";
import { FolderRow, ROW_LIMIT } from "@/components/FolderRow";
import { Hero } from "@/components/Hero";
import { FindAddons, ImportAddons } from "@/components/ImportAddons";
import { MediaRow, type RowEntry } from "@/components/MediaRow";
import { Button } from "@/components/ui";
import { useOpenItem } from "@/hooks/useOpenItem";
import { episodeCode, progress, subject } from "@/services/format";
import { hasSheet, inProgress, isContent } from "@/services/media";
import {
  useDirectory,
  useHistory,
  useImportSources,
  useMyList,
  usePins,
  usePlay,
  useProviders,
  useToggleMyList,
} from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import type { HistoryEntry, MediaItem, Pin } from "@/types";

export function HomePage() {
  const { data: history } = useHistory();
  const { data: list } = useMyList();
  const { data: pins } = usePins();
  const open = useOpenItem();
  const openRoute = useNavigation((state) => state.open);
  const visible = pins?.filter((pin) => !pin.hidden) ?? [];
  const started = history ? inProgress(history) : [];
  const firstPin = visible[0];

  if (!history || !list || !pins) return null;
  if (started.length === 0 && list.length === 0 && visible.length === 0) return <FirstSteps />;

  const continuing: RowEntry[] = started.slice(0, ROW_LIMIT).map((entry) => ({
    item: subject(entry),
    progress: progress(entry),
    caption: episodeCode(subject(entry)),
  }));
  const latest = started[0];
  const featured = latest ? subject(latest) : (list.find((item) => item.backdrop) ?? list[0]);
  return (
    <>
      {featured ? (
        <Featured item={featured} {...(latest && { entry: latest })} />
      ) : (
        firstPin && <FeaturedFromPin pin={firstPin} />
      )}
      <div className="mt-8 flex flex-col gap-9">
        {continuing.length > 0 && (
          <MediaRow
            id="continue"
            title="Continuar viendo"
            entries={continuing}
            onOpen={open}
            onMore={() => openRoute({ name: "history" })}
          />
        )}
        {list.length > 0 && (
          <MediaRow
            id="list"
            title="Mi lista"
            entries={list.slice(0, ROW_LIMIT).map((item) => ({ item }))}
            onOpen={open}
            onMore={() => openRoute({ name: "list" })}
          />
        )}
        {visible.map((pin, index) => (
          <FolderRow key={pin.id} folder={pin} eager={index === 0} />
        ))}
      </div>
    </>
  );
}

function Featured({ item, entry }: { item: MediaItem; entry?: HistoryEntry }) {
  const { data: list } = useMyList();
  const push = useNavigation((state) => state.push);
  const { mutate: play } = usePlay();
  const { mutate: toggle } = useToggleMyList();
  const open = useOpenItem();
  const saved = list?.some((candidate) => candidate.id === item.id) ?? false;
  return (
    <Hero item={item} heading="h1">
      {entry ? (
        <Button
          nav="hero:play"
          tone="primary"
          icon={Play}
          onClick={() =>
            play({ item: entry.item, context: entry.context, startAt: entry.position })
          }
        >
          Continuar
        </Button>
      ) : (
        <Button nav="hero:play" tone="primary" icon={Play} onClick={() => open(item)}>
          {item.playMode === "none" ? "Ver" : "Reproducir"}
        </Button>
      )}
      {hasSheet(item) && (
        <Button nav="hero:info" icon={Info} onClick={() => push({ name: "detail", item })}>
          Más información
        </Button>
      )}
      <Button
        nav="hero:list"
        icon={saved ? BookmarkCheck : Bookmark}
        onClick={() => toggle({ item, present: !saved })}
      >
        {saved ? "En mi lista" : "Añadir a mi lista"}
      </Button>
    </Hero>
  );
}

function FeaturedFromPin({ pin }: { pin: Pin }) {
  const { data } = useDirectory(pin.providerId, pin.path);
  const item =
    data?.items.find((candidate) => candidate.backdrop && candidate.plot) ??
    data?.items.find(isContent);
  return item ? <Featured item={item} /> : null;
}

function FirstSteps() {
  const { data: providers } = useProviders();
  const { data: sources } = useImportSources();
  if (!providers || !sources) return null;
  const ready = providers.filter((provider) => provider.enabled);
  return (
    <div className="pt-[8vh]">
      <h1 className="max-w-[18ch] text-[clamp(2.25rem,4.2vw,3.5rem)] leading-[1.04] font-semibold tracking-[-0.035em] text-balance">
        {ready.length > 0 ? "¿Qué te apetece ver?" : "Empieza por tus addons"}
      </h1>
      <p className="mt-4 mb-10 max-w-[34rem] leading-relaxed text-pretty text-muted">
        {ready.length > 0
          ? "Entra en un addon y fija aquí las carpetas que más uses. Lo que dejes a medias también aparecerá en esta pantalla."
          : sources.length > 0
            ? "Se copian de Kodi con sus ajustes y cuentas. Tu instalación no se toca y, una vez copiados, VELA no la necesita."
            : "Ponen el contenido. Búscalos en el repositorio oficial de Kodi o añade el de quien los publique."}
      </p>
      {ready.length > 0 ? (
        <div className="grid max-w-[60rem] grid-cols-[repeat(auto-fill,minmax(17rem,1fr))] gap-3">
          {ready.map((provider) => (
            <ProviderTile key={provider.id} provider={provider} />
          ))}
        </div>
      ) : (
        <div className="grid gap-6">
          {sources.length > 0 && <ImportAddons />}
          <FindAddons />
        </div>
      )}
    </div>
  );
}
