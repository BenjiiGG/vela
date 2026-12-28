import { X } from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { FolderRow } from "@/components/FolderRow";
import { ProgressLine } from "@/components/MediaCard";
import { MediaGrid } from "@/components/MediaGrid";
import { Button, IconButton, Message, PageTitle } from "@/components/ui";
import { useOpenItem } from "@/hooks/useOpenItem";
import { ago, clock, episodeCode, progress, subject } from "@/services/format";
import {
  useHistory,
  useMyList,
  usePlay,
  useProviders,
  useRemoveHistory,
} from "@/services/queries";
import { artwork } from "@/services/media";
import { useNavigation } from "@/stores/navigation";

export function SectionsPage({ kind }: { kind: "movies" | "series" }) {
  const { data: providers } = useProviders();
  const openRoute = useNavigation((state) => state.open);
  if (!providers) return null;
  const wanted = kind === "movies" ? "movie" : "series";
  const folders = providers
    .filter((provider) => provider.enabled)
    .flatMap((provider) =>
      provider.sections
        .filter((section) => section.kind === wanted)
        .map((section) => ({ ...section, providerId: provider.id })),
    );
  return (
    <>
      <PageTitle>{kind === "movies" ? "Películas" : "Series"}</PageTitle>
      {folders.length > 0 ? (
        <div className="flex flex-col gap-9">
          {folders.map((folder, index) => (
            <FolderRow key={folder.id} folder={folder} eager={index < 2} />
          ))}
        </div>
      ) : (
        <Message
          title={`Ningún addon ofrece listas de ${kind === "movies" ? "películas" : "series"}`}
          actions={
            <Button nav="sections:addons" onClick={() => openRoute({ name: "addons", tab: "installed" })}>
              Ver addons
            </Button>
          }
        >
          Entra en un addon para ver todo su contenido. Puedes fijar en Inicio las carpetas que más
          uses.
        </Message>
      )}
    </>
  );
}

export function ListPage() {
  const { data } = useMyList();
  const open = useOpenItem();
  if (!data) return null;
  return (
    <>
      <PageTitle>Mi lista</PageTitle>
      {data.length > 0 ? (
        <MediaGrid items={data} onOpen={open} />
      ) : (
        <Message title="Tu lista está vacía">
          Abre la ficha de una película o serie y elige «Añadir a mi lista» para guardarla aquí.
        </Message>
      )}
    </>
  );
}

export function HistoryPage() {
  const { data } = useHistory();
  const { mutate: play } = usePlay();
  const remove = useRemoveHistory();
  if (!data) return null;
  return (
    <>
      <PageTitle
        aside={
          data.length > 0 && (
            <Button nav="history:clear" tone="quiet" onClick={() => remove.mutate(null)}>
              Borrar historial
            </Button>
          )
        }
      >
        Historial
      </PageTitle>
      {data.length === 0 ? (
        <Message title="Todavía no has visto nada">
          Lo que reproduzcas desde VELA quedará aquí, con el punto exacto en el que lo dejaste.
        </Message>
      ) : (
        <ul className="grid max-w-[64rem] gap-1.5">
          {data.map((entry) => {
            const item = subject(entry);
            const code = [item.showTitle, episodeCode(item)].filter(Boolean).join(", ");
            return (
              <li key={item.id} className="flex items-center gap-3">
                <button
                  type="button"
                  data-nav={`history:${item.id}`}
                  onClick={() =>
                    play({
                      item: entry.item,
                      context: entry.context,
                      startAt: entry.watched ? null : entry.position,
                    })
                  }
                  className="flex min-w-0 flex-1 items-center gap-5 rounded-card p-2.5 text-left transition-colors duration-150 hover:bg-panel focus-visible:bg-panel"
                >
                  <span className="relative shrink-0 overflow-hidden rounded-control">
                    <Artwork source={artwork(item)} className="aspect-2/3 w-14" />
                    {!entry.watched && <ProgressLine value={progress(entry)} />}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-medium">{item.title}</span>
                    {code && <span className="block truncate text-[0.85rem] text-muted">{code}</span>}
                  </span>
                  <span className="shrink-0 text-right text-[0.85rem] text-muted">
                    <span className="block">
                      {entry.watched ? "Visto" : `${clock(entry.position)} de ${clock(entry.total)}`}
                    </span>
                    <span className="block">{ago(entry.updatedAt)}</span>
                  </span>
                </button>
                <IconButton
                  label={`Quitar «${item.title}» del historial`}
                  nav={`history-remove:${item.id}`}
                  icon={X}
                  onClick={() => remove.mutate(item.id)}
                />
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}
