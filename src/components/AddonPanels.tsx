import { LoaderCircle } from "lucide-react";
import { type ReactNode, useState } from "react";
import { bytes } from "@/services/format";
import { type AddonChange, useChangeAddon, useChangingAddon } from "@/services/queries";
import type { AddonState, Offer } from "@/types";
import { Panel } from "./AddonDialogs";
import { AddonIcon } from "./AddonTile";
import { Dialog } from "./Dialog";
import { Switch } from "./fields";
import { Button } from "./ui";

function Modal({ label, onClose, children }: { label: string; onClose: () => void; children: ReactNode }) {
  return (
    <Dialog label={label} onClose={onClose}>
      <div className="grid size-full place-items-center bg-night/75 p-6">{children}</div>
    </Dialog>
  );
}

function Facts({ facts }: { facts: [string, string | null][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5 text-[0.9rem]">
      {facts.map(
        ([name, value]) =>
          value && (
            <div key={name} className="contents">
              <dt className="text-muted">{name}</dt>
              <dd className="min-w-0 break-words">{value}</dd>
            </div>
          ),
      )}
    </dl>
  );
}

/** Lo que se va a instalar, antes de instalarlo. */
export function OfferPanel({
  offer,
  found = false,
  onClose,
}: {
  offer: Offer;
  /** Sale de una dirección o un archivo que ha dado el usuario. */
  found?: boolean;
  onClose: () => void;
}) {
  const { mutate: change } = useChangeAddon();
  const current = offer.installed === offer.version;
  const action =
    offer.kind === "repository" ? "Añadir repositorio" : offer.installed ? "Actualizar" : "Instalar";
  return (
    <Modal label={offer.name} onClose={onClose}>
      <Panel
        title=""
        actions={
          <>
            <Button nav="offer:cancel" tone="quiet" onClick={onClose}>Cerrar</Button>
            {!current && (
              <Button
                nav="offer:install"
                data-nav-start=""
                tone="primary"
                onClick={() => {
                  change({ type: "install", offer, found });
                  onClose();
                }}
              >
                {action}
              </Button>
            )}
          </>
        }
      >
        <div className="flex shrink-0 items-center gap-4 px-7 pt-6 pb-4">
          <AddonIcon source={offer.icon} />
          <div className="min-w-0">
            <h2 className="text-xl font-semibold tracking-tight text-balance">{offer.name}</h2>
            {offer.author && <p className="truncate text-[0.9rem] text-muted">{offer.author}</p>}
          </div>
        </div>
        <div className="min-h-0 overflow-y-auto px-7">
          <Facts
            facts={[
              ["Versión", offer.version],
              ["Tienes la", current ? null : offer.installed],
              ["Sale de", offer.origin],
              ["Ocupa", offer.size === null ? null : bytes(offer.size)],
            ]}
          />
          {(offer.description ?? offer.summary) && (
            <p className="mt-4 leading-relaxed whitespace-pre-line text-ink/80">
              {offer.description ?? offer.summary}
            </p>
          )}
          <p className="mt-4 text-[0.86rem] leading-relaxed text-pretty text-muted">
            {current
              ? "Ya tienes esta versión."
              : "Un addon es un programa y puede hacer lo mismo que cualquier otro en tu equipo. Instala solo los de gente en la que confíes."}
          </p>
        </div>
      </Panel>
    </Modal>
  );
}

/** De dónde sale un addon instalado, volver atrás o quitarlo. */
export function ManagePanel({ addon, onClose }: { addon: AddonState; onClose: () => void }) {
  const { mutate } = useChangeAddon();
  const [removing, setRemoving] = useState(false);
  const [data, setData] = useState(false);
  const { id, name } = addon;
  const isRepository = addon.kind === "repository";
  const change = (request: AddonChange) => {
    mutate(request);
    onClose();
  };
  if (removing) {
    return (
      <Modal label={`Quitar ${name}`} onClose={onClose}>
        <Panel
          key="remove"
          title={`¿Quitar ${name}?`}
          actions={
            <>
              <Button nav="manage:cancel" data-nav-start="" tone="quiet" onClick={onClose}>
                Cancelar
              </Button>
              <Button
                nav="manage:remove"
                tone="primary"
                onClick={() => change({ type: "remove", id, name, data })}
              >
                Quitar
              </Button>
            </>
          }
        >
          <div className="px-7 pt-2">
            <p className="leading-relaxed text-pretty text-ink/80">
              {isRepository
                ? "Los addons que instalaste desde él se quedan, pero VELA dejará de buscarles versiones nuevas ahí."
                : "Se quitarán también las carpetas suyas que tengas en Inicio. Mi lista y el historial se conservan."}
            </p>
            {!isRepository && (
              <div className="mt-5 flex items-center justify-between gap-6">
                <label htmlFor="remove-data">Borrar también sus ajustes y cuentas</label>
                <Switch id="remove-data" nav="manage:data" checked={data} onChange={setData} />
              </div>
            )}
          </div>
        </Panel>
      </Modal>
    );
  }
  return (
    <Modal label={name} onClose={onClose}>
      <Panel
        title={name}
        actions={
          <>
            <Button nav="manage:ask" tone="quiet" onClick={() => setRemoving(true)}>
              Quitar de VELA
            </Button>
            {addon.previous !== null && (
              <Button nav="manage:restore" onClick={() => change({ type: "restore", id, name })}>
                Volver a la {addon.previous}
              </Button>
            )}
            <Button nav="manage:close" data-nav-start="" tone="primary" onClick={onClose}>
              Cerrar
            </Button>
          </>
        }
      >
        <div className="px-7 pt-2">
          <Facts
            facts={[
              ["Versión", addon.version],
              ["Nueva", addon.update],
              ["Sale de", addon.origin ?? (isRepository ? null : "No consta. Se sabrá al buscar versiones nuevas.")],
            ]}
          />
        </div>
      </Panel>
    </Modal>
  );
}

export function UpdateButton({ addon }: { addon: AddonState }) {
  const { mutate: change } = useChangeAddon();
  const changing = useChangingAddon();
  const busy = changing === addon.id;
  if (addon.update === null && !busy) return null;
  return (
    <Button
      nav={`update:${addon.id}`}
      tone="primary"
      disabled={changing !== null}
      onClick={() => change({ type: "update", id: addon.id, name: addon.name })}
    >
      {busy && <LoaderCircle className="size-[1.1rem] animate-spin" aria-hidden />}
      {busy ? "Un momento" : "Actualizar"}
    </Button>
  );
}
