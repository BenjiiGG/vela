import { Compass, Download, Link, LoaderCircle } from "lucide-react";
import { useImportAddons, useImportSources } from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import { Button } from "./ui";

/** Trae los addons de Kodi. La instalación original solo se lee. */
export function ImportAddons() {
  const { data: sources = [] } = useImportSources();
  const add = useImportAddons();
  return (
    <ul className="grid max-w-[44rem] gap-3">
      {sources.map(({ path, addons }) => {
        const busy = add.isPending && add.variables === path;
        return (
          <li key={path} className="flex items-center gap-6 rounded-card bg-panel p-5">
            <div className="min-w-0 flex-1">
              <p className="text-[1.05rem] font-semibold tracking-tight">
                {addons.map((addon) => addon.name).join(", ")}
              </p>
              <p className="mt-0.5 truncate text-[0.85rem] text-muted">{path}</p>
            </div>
            <Button
              nav={`import:${path}`}
              tone="primary"
              disabled={add.isPending}
              onClick={() => add.mutate(path)}
              {...(!busy && { icon: Download })}
            >
              {busy && <LoaderCircle className="size-[1.1rem] animate-spin" aria-hidden />}
              {busy ? "Copiando" : "Traer addons"}
            </Button>
          </li>
        );
      })}
    </ul>
  );
}

/** Las formas de conseguir addons sin Kodi. */
export function FindAddons() {
  const open = useNavigation((state) => state.open);
  return (
    <div className="flex flex-wrap gap-3">
      <Button
        nav="find:explore"
        icon={Compass}
        onClick={() => open({ name: "addons", tab: "explore" })}
      >
        Explorar addons
      </Button>
      <Button
        nav="find:repositories"
        icon={Link}
        onClick={() => open({ name: "addons", tab: "repositories" })}
      >
        Añadir un repositorio
      </Button>
    </div>
  );
}
