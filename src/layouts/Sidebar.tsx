import {
  Bookmark,
  Clapperboard,
  History,
  House,
  type LucideIcon,
  PanelLeft,
  Puzzle,
  Search,
  Settings,
  Tv,
} from "lucide-react";
import { useState } from "react";
import { useAddons } from "@/services/queries";
import { useNavigation } from "@/stores/navigation";
import type { Route } from "@/types";

const SECTIONS: { route: Route; label: string; icon: LucideIcon }[] = [
  { route: { name: "home" }, label: "Inicio", icon: House },
  { route: { name: "search" }, label: "Buscar", icon: Search },
  { route: { name: "movies" }, label: "Películas", icon: Clapperboard },
  { route: { name: "series" }, label: "Series", icon: Tv },
  { route: { name: "list" }, label: "Mi lista", icon: Bookmark },
  { route: { name: "history" }, label: "Historial", icon: History },
  { route: { name: "addons", tab: "installed" }, label: "Addons", icon: Puzzle },
  { route: { name: "settings", section: "general" }, label: "Ajustes", icon: Settings },
];

const STORAGE = "vela.sidebar";

export function Sidebar() {
  const [open, setOpen] = useState(() => localStorage.getItem(STORAGE) === "open");
  // Dentro de una carpeta o ficha sigue marcada la sección de origen.
  const current = useNavigation((state) => {
    const names = new Set(SECTIONS.map((section) => section.route.name));
    return state.stack.findLast((visit) => names.has(visit.route.name))?.route.name;
  });
  const openRoute = useNavigation((state) => state.open);
  const { data: addons } = useAddons();
  const news = addons?.addons.some((addon) => addon.update !== null) ?? false;
  const toggle = () => {
    localStorage.setItem(STORAGE, open ? "closed" : "open");
    setOpen(!open);
  };
  return (
    <nav
      data-zone="sidebar"
      aria-label="Secciones"
      className={`relative z-10 flex shrink-0 flex-col gap-1 px-3 py-5 transition-[width] duration-200 ease-out-soft ${open ? "w-52" : "w-[4.25rem]"}`}
    >
      <div className="mb-5 flex h-9 items-center gap-3 overflow-hidden px-1.5" aria-hidden>
        <SailMark />
        <span
          className={`text-lg font-semibold tracking-[-0.02em] transition-opacity duration-150 ${open ? "opacity-100" : "opacity-0"}`}
        >
          Vela
        </span>
      </div>
      {SECTIONS.map(({ route, label, icon: Icon }) => {
        const active = route.name === current;
        const marked = route.name === "addons" && news;
        return (
          <button
            key={route.name}
            type="button"
            data-nav={`side:${route.name}`}
            aria-current={active ? "page" : undefined}
            aria-label={marked ? `${label}, hay versiones nuevas` : label}
            title={open ? undefined : label}
            onClick={() => openRoute(route)}
            className={`flex h-11 items-center gap-3.5 overflow-hidden rounded-control px-3 text-left transition-colors duration-150 ${active ? "bg-raised text-ink" : "text-muted hover:text-ink"} ${route.name === "settings" ? "mt-auto" : ""}`}
          >
            <span className="relative shrink-0">
              <Icon
                className={`size-5 ${active ? "text-accent" : ""}`}
                strokeWidth={active ? 2.2 : 1.8}
                aria-hidden
              />
              {marked && (
                <span className="absolute -top-1 -right-1 size-2 rounded-full bg-accent ring-2 ring-night" />
              )}
            </span>
            <span
              className={`text-[0.92rem] font-medium whitespace-nowrap transition-opacity duration-150 ${open ? "opacity-100" : "opacity-0"}`}
            >
              {label}
            </span>
          </button>
        );
      })}
      <button
        type="button"
        data-nav="side:toggle"
        aria-label={open ? "Plegar menú" : "Desplegar menú"}
        title={open ? "Plegar menú" : "Desplegar menú"}
        onClick={toggle}
        className="flex h-11 items-center rounded-control px-3 text-muted transition-colors duration-150 hover:text-ink"
      >
        <PanelLeft className="size-5 shrink-0" strokeWidth={1.8} aria-hidden />
      </button>
    </nav>
  );
}

function SailMark() {
  return (
    <svg viewBox="236 160 584 670" className="h-7 w-8 shrink-0" aria-hidden>
      <path d="M556 178c150 128 236 306 244 526a18 18 0 0 1-18 18H574a18 18 0 0 1-18-18V178Z" className="fill-ink" />
      <path d="M492 322v382a18 18 0 0 1-18 18H266a18 18 0 0 1-15-28c94-146 175-270 241-372Z" className="fill-accent" />
      <path d="M262 790h500" className="stroke-ink" strokeWidth="44" strokeLinecap="round" />
    </svg>
  );
}
