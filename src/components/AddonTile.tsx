import { Puzzle } from "lucide-react";
import type { ReactNode } from "react";
import { useNavigation } from "@/stores/navigation";
import type { ProviderInfo } from "@/types";
import { Artwork } from "./Artwork";

export function AddonIcon({ source }: { source: string | null }) {
  return source ? (
    <Artwork
      source={source}
      fit="contain"
      className="size-14 shrink-0 rounded-control bg-transparent"
    />
  ) : (
    <span className="grid size-14 shrink-0 place-items-center rounded-control bg-raised">
      <Puzzle className="size-6 text-muted" strokeWidth={1.7} aria-hidden />
    </span>
  );
}

export function AddonTile({
  nav,
  icon,
  name,
  disabled = false,
  onClick,
  children,
}: {
  nav: string;
  icon: string | null;
  name: string;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      data-nav={nav}
      disabled={disabled}
      onClick={onClick}
      className="flex size-full items-center gap-4 rounded-card bg-panel p-4 text-left transition-colors duration-150 hover:bg-raised focus-visible:bg-raised disabled:opacity-50"
    >
      <AddonIcon source={icon} />
      <span className="min-w-0">
        <span className="block truncate text-[1.05rem] font-semibold tracking-tight">{name}</span>
        <span className="mt-0.5 line-clamp-2 text-[0.85rem] leading-snug text-muted">
          {children}
        </span>
      </span>
    </button>
  );
}

/** Un addon instalado: al pulsarlo se entra en él. */
export function ProviderTile({ provider, note }: { provider: ProviderInfo; note?: string }) {
  const push = useNavigation((state) => state.push);
  const text = note ?? provider.summary ?? `Versión ${provider.version ?? "desconocida"}`;
  return (
    <AddonTile
      nav={`provider:${provider.id}`}
      icon={provider.icon}
      name={provider.name}
      disabled={!provider.enabled}
      onClick={() =>
        push({
          name: "browse",
          providerId: provider.id,
          path: provider.root,
          title: provider.name,
        })
      }
    >
      {provider.enabled ? text : "Desactivado"}
    </AddonTile>
  );
}
