import { useQuery } from "@tanstack/react-query";
import { ArrowDown, ArrowUp, Eye, EyeOff, Trash2 } from "lucide-react";
import { Choice, Setting, Toggle } from "@/components/fields";
import { Button, IconButton, Message, PageTitle } from "@/components/ui";
import { api } from "@/services/api";
import { bytes } from "@/services/format";
import {
  queryClient,
  usePins,
  useProviders,
  useReplacePins,
  useSaveSettings,
  useSettings,
} from "@/services/queries";
import { useApp } from "@/stores/app";
import { useNavigation } from "@/stores/navigation";
import type { CardSize, Pin, Settings, SettingsSection } from "@/types";

const SECTIONS: { id: SettingsSection; label: string }[] = [
  { id: "general", label: "General" },
  { id: "appearance", label: "Apariencia" },
  { id: "home", label: "Inicio" },
  { id: "playback", label: "Reproducción" },
  { id: "performance", label: "Rendimiento" },
  { id: "diagnostics", label: "Diagnóstico" },
];

const ACCENTS = [
  { value: "#8B9DFF", label: "Azul vela" },
  { value: "#6FD3C1", label: "Verde agua" },
  { value: "#F2C27B", label: "Arena" },
  { value: "#F59A9A", label: "Coral" },
  { value: "#C9A2F5", label: "Lavanda" },
  { value: "#F5F5F7", label: "Blanco" },
];

type Save = (change: (settings: Settings) => Settings) => void;

export function SettingsPage({ section }: { section: SettingsSection }) {
  const replace = useNavigation((state) => state.replace);
  const { data: settings } = useSettings();
  const save = useSaveSettings();
  return (
    <>
      <PageTitle>Ajustes</PageTitle>
      <div className="flex gap-12">
        <div data-zone="tabs" role="tablist" aria-label="Categorías" aria-orientation="vertical" className="flex w-44 shrink-0 flex-col gap-1">
          {SECTIONS.map(({ id, label }) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={id === section}
              data-nav={`settings:${id}`}
              onClick={() => replace({ name: "settings", section: id })}
              className={`h-10 rounded-control px-3.5 text-left text-[0.92rem] font-medium transition-colors duration-150 ${id === section ? "bg-raised text-ink" : "text-muted hover:text-ink"}`}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="max-w-[44rem] min-w-0 flex-1">
          {settings && <Section section={section} settings={settings} save={save} />}
        </div>
      </div>
    </>
  );
}

function Section({
  section,
  settings,
  save,
}: {
  section: SettingsSection;
  settings: Settings;
  save: Save;
}) {
  switch (section) {
    case "general":
      return <General settings={settings} save={save} />;
    case "appearance":
      return <Appearance settings={settings} save={save} />;
    case "home":
      return <HomeSections />;
    case "playback":
      return <Playback settings={settings} save={save} />;
    case "performance":
      return <Performance settings={settings} save={save} />;
    case "diagnostics":
      return <DiagnosticsPanel />;
  }
}

function General({ settings, save }: { settings: Settings; save: Save }) {
  const { general } = settings;
  const change = (patch: Partial<Settings["general"]>) =>
    save((current) => ({ ...current, general: { ...current.general, ...patch } }));
  return (
    <>
      <Toggle
        label="Abrir a pantalla completa"
        hint="También puedes cambiarla en cualquier momento con la tecla F."
        checked={general.startFullscreen}
        onChange={(startFullscreen) => change({ startFullscreen })}
      />
      <Toggle
        label="Avisar de versiones nuevas de los addons"
        hint="VELA las busca al abrirse. Instalarlas lo decides tú."
        checked={general.checkUpdates}
        onChange={(checkUpdates) => change({ checkUpdates })}
      />
    </>
  );
}

function Appearance({ settings, save }: { settings: Settings; save: Save }) {
  const { appearance } = settings;
  const change = (patch: Partial<Settings["appearance"]>) =>
    save((current) => ({ ...current, appearance: { ...current.appearance, ...patch } }));
  return (
    <>
      <Setting label="Color de acento">
        <div className="flex items-center gap-2.5" role="radiogroup" aria-label="Color de acento">
          {ACCENTS.map(({ value, label }) => {
            const active = value.toLowerCase() === appearance.accent.toLowerCase();
            return (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={active}
                aria-label={label}
                title={label}
                data-nav={`accent:${value}`}
                onClick={() => change({ accent: value })}
                className={`size-7 rounded-full ${active ? "ring-2 ring-ink ring-offset-3 ring-offset-night" : ""}`}
                style={{ background: value }}
              />
            );
          })}
        </div>
      </Setting>
      <Choice<CardSize>
        label="Tamaño de las carátulas"
        value={appearance.cardSize}
        options={[
          ["small", "Pequeño"],
          ["medium", "Mediano"],
          ["large", "Grande"],
        ]}
        onChange={(cardSize) => change({ cardSize })}
      />
      <Choice<number>
        label="Tamaño de la interfaz"
        value={appearance.scale}
        options={[
          [85, "85 %"],
          [100, "100 %"],
          [115, "115 %"],
          [130, "130 %"],
          [150, "150 %"],
        ]}
        onChange={(scale) => change({ scale })}
      />
      <Toggle
        label="Modo televisión"
        hint="Agranda todo para verlo desde el sofá."
        checked={appearance.tvMode}
        onChange={(tvMode) => change({ tvMode })}
      />
      <Toggle
        label="Reducir movimiento"
        hint="Quita animaciones y desplazamientos suaves."
        checked={appearance.reduceMotion}
        onChange={(reduceMotion) => change({ reduceMotion })}
      />
    </>
  );
}

function HomeSections() {
  const { data: pins = [] } = usePins();
  const replace = useReplacePins();
  const openRoute = useNavigation((state) => state.open);
  if (pins.length === 0) {
    return (
      <Message
        title="No has fijado ninguna carpeta"
        actions={
          <Button nav="pins:addons" onClick={() => openRoute({ name: "addons", tab: "installed" })}>
            Ver addons
          </Button>
        }
      >
        Entra en una carpeta de un addon y pulsa el icono de la chincheta. Aparecerá como una fila en
        Inicio y podrás ordenarla desde aquí.
      </Message>
    );
  }
  const move = (index: number, step: -1 | 1) => {
    const next = [...pins];
    const [moved] = next.splice(index, 1);
    if (!moved) return;
    next.splice(index + step, 0, moved);
    replace.mutate(next);
  };
  const update = (id: string, patch: Partial<Pin>) =>
    replace.mutate(pins.map((pin) => (pin.id === id ? { ...pin, ...patch } : pin)));
  return (
    <ol className="grid gap-1.5">
      {pins.map((pin, index) => (
        <li key={pin.id} className="flex items-center gap-1 rounded-control bg-panel py-1.5 pr-2 pl-4">
          <span className={`flex-1 truncate font-medium ${pin.hidden ? "text-muted" : ""}`}>
            {pin.title}
          </span>
          <IconButton
            label={`Subir ${pin.title}`}
            nav={`pin-up:${pin.id}`}
            icon={ArrowUp}
            disabled={index === 0}
            onClick={() => move(index, -1)}
          />
          <IconButton
            label={`Bajar ${pin.title}`}
            nav={`pin-down:${pin.id}`}
            icon={ArrowDown}
            disabled={index === pins.length - 1}
            onClick={() => move(index, 1)}
          />
          <IconButton
            label={pin.hidden ? `Mostrar ${pin.title}` : `Ocultar ${pin.title}`}
            nav={`pin-hide:${pin.id}`}
            icon={pin.hidden ? EyeOff : Eye}
            onClick={() => update(pin.id, { hidden: !pin.hidden })}
          />
          <IconButton
            label={`Quitar ${pin.title}`}
            nav={`pin-remove:${pin.id}`}
            icon={Trash2}
            onClick={() => replace.mutate(pins.filter((other) => other.id !== pin.id))}
          />
        </li>
      ))}
    </ol>
  );
}

function Playback({ settings, save }: { settings: Settings; save: Save }) {
  const { playback } = settings;
  const change = (patch: Partial<Settings["playback"]>) =>
    save((current) => ({ ...current, playback: { ...current.playback, ...patch } }));
  return (
    <>
      <Toggle
        label="Vídeo a pantalla completa"
        hint="Al empezar un vídeo. Al terminar, la ventana vuelve a como estaba."
        checked={playback.fullscreen}
        onChange={(fullscreen) => change({ fullscreen })}
      />
      <Toggle
        label="Decodificar con la tarjeta gráfica"
        hint="Consume menos. Desactívalo si ves colores raros o cortes; se aplica al siguiente vídeo."
        checked={playback.hardwareDecoding}
        onChange={(hardwareDecoding) => change({ hardwareDecoding })}
      />
    </>
  );
}

function Performance({ settings, save }: { settings: Settings; save: Save }) {
  const { performance } = settings;
  const notify = useApp((state) => state.notify);
  const change = (patch: Partial<Settings["performance"]>) =>
    save((current) => ({ ...current, performance: { ...current.performance, ...patch } }));
  const clear = async () => {
    try {
      await api.clearCache();
      queryClient.removeQueries({ queryKey: ["browse"] });
      void queryClient.invalidateQueries({ queryKey: ["diagnostics"] });
      notify("Caché vacía");
    } catch {
      notify("No se ha podido vaciar la caché.", "error");
    }
  };
  return (
    <>
      <Choice<number>
        label="Dar por buenas las carpetas durante"
        hint="Pasado ese tiempo se siguen mostrando al momento, pero se actualizan por detrás."
        value={performance.directoryTtlMinutes}
        options={[
          [5, "5 min"],
          [30, "30 min"],
          [120, "2 h"],
          [1440, "1 día"],
        ]}
        onChange={(directoryTtlMinutes) => change({ directoryTtlMinutes })}
      />
      <Choice<number>
        label="Espacio para imágenes"
        value={performance.imageCacheMb}
        options={[
          [256, "256 MB"],
          [512, "512 MB"],
          [1024, "1 GB"],
          [4096, "4 GB"],
        ]}
        onChange={(imageCacheMb) => change({ imageCacheMb })}
      />
      <Setting label="Vaciar la caché" hint="Borra carpetas e imágenes guardadas. Tu lista y tu historial no se tocan.">
        <Button nav="cache:clear" onClick={() => void clear()}>Vaciar</Button>
      </Setting>
    </>
  );
}

function DiagnosticsPanel() {
  const { data } = useQuery({
    queryKey: ["diagnostics"],
    queryFn: api.diagnostics,
    staleTime: 0,
    refetchInterval: 5000,
  });
  const { data: providers = [] } = useProviders();
  if (!data) return null;
  const addons = Object.entries(Object.groupBy(data.timings, (timing) => timing.addon))
    .map(([id, timings = []]) => {
      const sorted = timings.map((timing) => timing.millis).sort((a, b) => a - b);
      return {
        id,
        name: providers.find((provider) => provider.id === id)?.name ?? id,
        count: sorted.length,
        median: sorted[Math.floor(sorted.length / 2)] ?? 0,
        worst: sorted.at(-1) ?? 0,
        failed: timings.filter((timing) => !timing.ok).length,
      };
    })
    .sort((a, b) => b.worst - a.worst);
  return (
    <>
      <Setting label="VELA" hint={`Versión ${data.velaVersion}`} />
      <Setting label="Carpeta de los addons" hint={data.addonsFolder} />
      <Setting label="Imágenes guardadas" hint={bytes(data.imageCacheBytes)} />
      <h2 className="mt-8 mb-3 text-lg font-semibold tracking-tight">
        Tiempos de respuesta de los addons
      </h2>
      {addons.length === 0 ? (
        <p className="text-muted">Todavía no hay peticiones que medir.</p>
      ) : (
        <table className="w-full text-left text-[0.88rem] tabular-nums">
          <thead className="text-muted">
            <tr className="border-b border-line">
              <th className="py-2 font-medium">Addon</th>
              <th className="py-2 text-right font-medium">Veces</th>
              <th className="py-2 text-right font-medium">Mediana</th>
              <th className="py-2 text-right font-medium">Peor</th>
              <th className="py-2 text-right font-medium">Fallos</th>
            </tr>
          </thead>
          <tbody>
            {addons.map((row) => (
              <tr key={row.id} className="border-b border-line">
                <td className="py-2">{row.name}</td>
                <td className="py-2 text-right">{row.count}</td>
                <td className="py-2 text-right">{row.median} ms</td>
                <td className="py-2 text-right">{row.worst} ms</td>
                <td className="py-2 text-right">{row.failed}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
