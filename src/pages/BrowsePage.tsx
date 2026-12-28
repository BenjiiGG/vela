import { Pin, PinOff, RotateCw } from "lucide-react";
import { useEffect } from "react";
import { DirectoryError } from "@/components/DirectoryError";
import { GridSkeleton, MediaGrid } from "@/components/MediaGrid";
import { Button, IconButton, Message, PageTitle } from "@/components/ui";
import { useOpenItem } from "@/hooks/useOpenItem";
import { toVelaError } from "@/services/api";
import { ago } from "@/services/format";
import {
  useAddPin,
  useDirectory,
  usePins,
  useRefreshDirectory,
  useReplacePins,
} from "@/services/queries";
import { useNavigation } from "@/stores/navigation";

export function BrowsePage({
  providerId,
  path,
  title,
}: {
  providerId: string;
  path: string;
  title: string;
}) {
  const { data, error, refetch } = useDirectory(providerId, path);
  const refresh = useRefreshDirectory();
  const back = useNavigation((state) => state.back);
  const open = useOpenItem();
  // Se ha cerrado sin contestar la pregunta del addon: aquí no hay nada que ver.
  const dismissed = error !== null && !data && toVelaError(error).code === "cancelled";
  useEffect(() => {
    if (dismissed) back();
  }, [dismissed, back]);
  return (
    <>
      <PageTitle
        aside={
          data && (
            <>
              <span className="mr-2 hidden text-[0.85rem] text-muted md:inline">
                Actualizado {ago(data.fetchedAt)}
              </span>
              <IconButton
                label="Actualizar"
                nav="browse:refresh"
                icon={RotateCw}
                disabled={refresh.isPending}
                className={refresh.isPending ? "[&>svg]:animate-spin" : ""}
                onClick={() => refresh.mutate({ providerId, path })}
              />
              {!data.interactive && (
                <PinButton providerId={providerId} path={path} title={title} />
              )}
            </>
          )
        }
      >
        {title}
      </PageTitle>
      {data ? (
        data.items.length > 0 ? (
          <MediaGrid items={data.items} onOpen={open} />
        ) : (
          <Message
            title="Aquí no hay nada"
            actions={<Button nav="empty:back" onClick={back}>Volver</Button>}
          >
            El addon ha devuelto la carpeta vacía.
          </Message>
        )
      ) : error ? (
        <DirectoryError error={error} onRetry={() => void refetch()} />
      ) : (
        <GridSkeleton />
      )}
    </>
  );
}

function PinButton(folder: { providerId: string; path: string; title: string }) {
  const { data: pins } = usePins();
  const add = useAddPin();
  const replace = useReplacePins();
  const pinned = pins?.some((pin) => pin.path === folder.path) ?? false;
  return (
    <IconButton
      label={pinned ? "Quitar de Inicio" : "Fijar en Inicio"}
      nav="browse:pin"
      icon={pinned ? PinOff : Pin}
      active={pinned}
      onClick={() => {
        if (pinned) replace.mutate((pins ?? []).filter((pin) => pin.path !== folder.path));
        else add.mutate(folder);
      }}
    />
  );
}
