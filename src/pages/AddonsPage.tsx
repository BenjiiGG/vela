import { Ellipsis, RefreshCw, SlidersHorizontal } from "lucide-react";
import { useState } from "react";
import { ManagePanel, UpdateButton } from "@/components/AddonPanels";
import { ProviderTile } from "@/components/AddonTile";
import { FindAddons, ImportAddons } from "@/components/ImportAddons";
import { Switch } from "@/components/fields";
import { Button, IconButton, Message, PageTitle } from "@/components/ui";
import { ago } from "@/services/format";
import {
  useAddonSettings,
  useAddons,
  useCheckAddons,
  useImportSources,
  useProviders,
  useSaveSettings,
} from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import type { AddonsTab, ProviderInfo } from "@/types";
import { ExploreAddons } from "./ExploreAddons";
import { Repositories } from "./Repositories";

const TABS: { id: AddonsTab; label: string }[] = [
  { id: "installed", label: "Instalados" },
  { id: "explore", label: "Explorar" },
  { id: "repositories", label: "Repositorios" },
];

export function AddonsPage({ tab }: { tab: AddonsTab }) {
  const replace = useNavigation((state) => state.replace);
  return (
    <>
      <PageTitle aside={tab !== "explore" && <CheckUpdates />}>Addons</PageTitle>
      <div
        data-zone="tabs"
        role="tablist"
        aria-label="Addons"
        className="mb-7 flex w-fit gap-1 rounded-control bg-panel p-1"
      >
        {TABS.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={id === tab}
            data-nav={`addons:${id}`}
            onClick={() => replace({ name: "addons", tab: id })}
            className={`h-9 rounded-[0.3rem] px-4 text-[0.92rem] font-medium transition-colors duration-150 ${id === tab ? "bg-raised-hover text-ink" : "text-muted hover:text-ink"}`}
          >
            {label}
          </button>
        ))}
      </div>
      {tab === "installed" && <Installed />}
      {tab === "explore" && <ExploreAddons />}
      {tab === "repositories" && <Repositories />}
    </>
  );
}

function CheckUpdates() {
  const { data } = useAddons();
  const check = useCheckAddons();
  const { data: providers = [] } = useProviders();
  if (!data || (providers.length === 0 && data.addons.every((addon) => addon.builtIn))) return null;
  const failed = data.failed.join(", ");
  return (
    <>
      <p role="status" className="mr-2 text-[0.86rem] text-muted">
        {check.isPending
          ? "Buscando versiones nuevas"
          : failed
            ? `Sin respuesta para ${failed}`
            : data.checkedAt !== null && `Comprobado ${ago(data.checkedAt)}`}
      </p>
      <Button
        nav="addons:check"
        disabled={check.isPending}
        onClick={() => check.mutate(undefined)}
        icon={RefreshCw}
      >
        Buscar versiones nuevas
      </Button>
    </>
  );
}

function Installed() {
  const { data: providers } = useProviders();
  const { data: addons } = useAddons();
  const { data: sources = [] } = useImportSources();
  const save = useSaveSettings();
  const { mutate: openSettings } = useAddonSettings();
  const [managing, setManaging] = useState<string | null>(null);
  const toggle = (provider: ProviderInfo) =>
    save((settings) => ({
      ...settings,
      disabledProviders: provider.enabled
        ? [...settings.disabledProviders, provider.id]
        : settings.disabledProviders.filter((id) => id !== provider.id),
    }));
  if (!providers) return null;
  const stateOf = (id: string) => addons?.addons.find((addon) => addon.id === id);
  const managed = managing === null ? undefined : stateOf(managing);
  return (
    <>
      {providers.length > 0 ? (
        <ul className="mb-12 grid max-w-[64rem] gap-3">
          {providers.map((provider) => {
            const state = stateOf(provider.id);
            return (
              <li key={provider.id} className="flex items-center gap-3">
                <div className="min-w-0 flex-1">
                  <ProviderTile
                    provider={provider}
                    {...(state?.update && {
                      note: `Hay una versión nueva, la ${state.update}. Tienes la ${state.version}.`,
                    })}
                  />
                </div>
                {state && <UpdateButton addon={state} />}
                {provider.capabilities.settings && (
                  <IconButton
                    label={`Ajustes de ${provider.name}`}
                    nav={`settings:${provider.id}`}
                    icon={SlidersHorizontal}
                    onClick={() => openSettings(provider.id)}
                  />
                )}
                <IconButton
                  label={`Más sobre ${provider.name}`}
                  nav={`manage:${provider.id}`}
                  icon={Ellipsis}
                  onClick={() => setManaging(provider.id)}
                />
                <Switch
                  nav={`toggle:${provider.id}`}
                  checked={provider.enabled}
                  aria-label={`Usar ${provider.name}`}
                  title={provider.enabled ? "Desactivar" : "Activar"}
                  onChange={() => toggle(provider)}
                />
              </li>
            );
          })}
        </ul>
      ) : (
        <Message title="Aún no tienes addons" actions={<FindAddons />}>
          Los addons ponen el contenido. Búscalos en el repositorio oficial de Kodi o añade el de
          quien los publique.
        </Message>
      )}
      {sources.length > 0 && (
        <section aria-labelledby="import-title">
          <h2 id="import-title" className="text-lg font-semibold tracking-tight">
            Traer de Kodi
          </h2>
          <p className="mt-1 mb-4 max-w-[40rem] text-[0.9rem] leading-relaxed text-pretty text-muted">
            {providers.length > 0
              ? "Copia los addons y repositorios que te falten o que allí sean más nuevos. Los ajustes que ya tienes en VELA se conservan."
              : "Se copian con sus ajustes y cuentas. Tu instalación de Kodi no se toca y, una vez copiados, VELA no la necesita."}
          </p>
          <ImportAddons />
        </section>
      )}
      {managed && <ManagePanel addon={managed} onClose={() => setManaging(null)} />}
    </>
  );
}
