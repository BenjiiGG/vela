import { Ellipsis, FileArchive, LoaderCircle } from "lucide-react";
import { useState } from "react";
import { FIELD } from "@/components/AddonDialogs";
import { ManagePanel, OfferPanel, UpdateButton } from "@/components/AddonPanels";
import { AddonIcon } from "@/components/AddonTile";
import { Button, IconButton } from "@/components/ui";
import { useAddons, useLocateAddon, useOpenAddonFile } from "@/services/queries";
import type { Offer } from "@/types";

/** De dónde salen los addons, y cómo añadir más sitios. */
export function Repositories() {
  const { data } = useAddons();
  const locate = useLocateAddon();
  const openFile = useOpenAddonFile();
  const [address, setAddress] = useState("");
  const [found, setFound] = useState<Offer | null>(null);
  const [managing, setManaging] = useState<string | null>(null);
  const busy = locate.isPending || openFile.isPending;
  const repositories = data?.addons.filter((addon) => addon.kind === "repository") ?? [];
  const managed = repositories.find((repository) => repository.id === managing);
  return (
    <>
      <section aria-labelledby="add-title" className="max-w-[44rem]">
        <h2 id="add-title" className="text-lg font-semibold tracking-tight">Añadir</h2>
        <p className="mt-1 mb-4 text-[0.9rem] leading-relaxed text-pretty text-muted">
          Pega la dirección de un repositorio de Kodi, de un archivo .zip o de un proyecto de GitHub.
          Verás qué es antes de instalar nada.
        </p>
        <form
          className="flex flex-wrap gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            if (address.trim() && !busy) locate.mutate(address, { onSuccess: setFound });
          }}
        >
          <input
            type="text"
            inputMode="url"
            data-nav="repositories:address"
            aria-label="Dirección"
            placeholder="https://"
            spellCheck={false}
            autoComplete="off"
            value={address}
            onChange={(event) => setAddress(event.target.value)}
            className={`h-10 min-w-[16rem] flex-1 ${FIELD}`}
          />
          <Button
            nav="repositories:locate"
            tone="primary"
            disabled={busy || address.trim() === ""}
            onClick={(event) => event.currentTarget.form?.requestSubmit()}
          >
            {locate.isPending && <LoaderCircle className="size-[1.1rem] animate-spin" aria-hidden />}
            {locate.isPending ? "Buscando" : "Buscar"}
          </Button>
          <Button
            nav="repositories:file"
            icon={FileArchive}
            disabled={busy}
            onClick={() => openFile.mutate(undefined, { onSuccess: setFound })}
          >
            Elegir un .zip
          </Button>
        </form>
      </section>
      <section aria-labelledby="list-title" className="mt-11 max-w-[44rem]">
        <h2 id="list-title" className="mb-4 text-lg font-semibold tracking-tight">
          Repositorios que usa VELA
        </h2>
        <ul className="grid gap-3">
          {repositories.map((repository) => (
            <li key={repository.id} className="flex items-center gap-4 rounded-card bg-panel p-4">
              <AddonIcon source={repository.icon} />
              <div className="min-w-0 flex-1">
                <p className="truncate text-[1.05rem] font-semibold tracking-tight">
                  {repository.name}
                </p>
                <p
                  className={`mt-0.5 text-[0.85rem] leading-snug ${repository.problem ? "text-danger" : "text-muted"}`}
                >
                  {repository.problem ??
                    (repository.builtIn ? "Viene con VELA" : `Versión ${repository.version}`)}
                </p>
              </div>
              <UpdateButton addon={repository} />
              {!repository.builtIn && (
                <IconButton
                  label={`Más sobre ${repository.name}`}
                  nav={`manage:${repository.id}`}
                  icon={Ellipsis}
                  onClick={() => setManaging(repository.id)}
                />
              )}
            </li>
          ))}
        </ul>
      </section>
      {found && (
        <OfferPanel
          offer={found}
          found
          onClose={() => {
            setFound(null);
            setAddress("");
          }}
        />
      )}
      {managed && <ManagePanel addon={managed} onClose={() => setManaging(null)} />}
    </>
  );
}
