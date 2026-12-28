import { create } from "zustand";
import { focusedId } from "@/services/focus";
import type { Route } from "@/types";

/** Una pantalla visitada, con lo necesario para volver a dejarla igual. */
export interface Visit {
  key: number;
  route: Route;
  scroll: number;
  focus: string | null;
}

interface Navigation {
  stack: Visit[];
  /** Entra en una pantalla nueva desde la actual. */
  push: (route: Route) => void;
  /** Cambia de sección: se empieza de cero. */
  open: (route: Route) => void;
  /** Cambia la pantalla actual sin crear un paso atrás. */
  replace: (route: Route) => void;
  back: () => boolean;
}

export const SCROLLER = "vela-scroller";

let nextKey = 1;
const visit = (route: Route): Visit => ({ key: nextKey++, route, scroll: 0, focus: null });

function remembering(stack: Visit[]): Visit[] {
  const last = stack.at(-1);
  if (!last) return stack;
  const scroll = document.getElementById(SCROLLER)?.scrollTop ?? 0;
  return [...stack.slice(0, -1), { ...last, scroll, focus: focusedId() }];
}

export const useNavigation = create<Navigation>()((set, get) => ({
  stack: [visit({ name: "home" })],
  push: (route) => set(({ stack }) => ({ stack: [...remembering(stack), visit(route)] })),
  open: (route) =>
    set({ stack: route.name === "home" ? [visit(route)] : [visit({ name: "home" }), visit(route)] }),
  replace: (route) =>
    set(({ stack }) => {
      const last = stack.at(-1);
      return last ? { stack: [...stack.slice(0, -1), { ...last, route }] } : {};
    }),
  back: () => {
    const { stack } = get();
    if (stack.length < 2) return false;
    set({ stack: stack.slice(0, -1) });
    return true;
  },
}));

export const useVisit = (): Visit =>
  useNavigation((state) => {
    const last = state.stack.at(-1);
    if (!last) throw new Error("La pila de navegación nunca queda vacía");
    return last;
  });
