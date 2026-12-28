import { type Direction, facing, nearest } from "./spatial";

/** Marca de los elementos a los que se llega con flechas o mando. */
export const NAV = "data-nav";
/** Un cuadro abierto atrapa el foco mientras exista. */
export const TRAP = "data-nav-trap";
/** Dentro de un cuadro, dónde empieza el foco. Si no, en lo primero. */
export const START = "data-nav-start";

/**
 * Zona de navegación: barra lateral, contenido, pestañas o reproductor.
 * Las flechas agotan la zona actual antes de cruzar a la contigua.
 */
export const ZONE = "data-zone";

/** Al entrar en la barra o en las pestañas se va a la opción activa. */
const CURRENT = `[aria-current=page], [${ZONE}=tabs] [aria-selected=true]`;

/** Último elemento enfocado en cada zona, para volver a él al regresar. */
const remembered = new Map<string, string>();

const reducedMotion = () => document.documentElement.dataset.motion === "reduced";

/** El cuadro abierto encima de todo. */
export function topTrap(): Element | null {
  return [...document.querySelectorAll(`[${TRAP}]`)].at(-1) ?? null;
}

const scope = (): ParentNode => topTrap() ?? document;

function reachable(): HTMLElement[] {
  return [...scope().querySelectorAll<HTMLElement>(`[${NAV}]`)].filter(
    (element) => !element.matches(":disabled") && element.getClientRects().length > 0,
  );
}

export function focusElement(element: HTMLElement): void {
  element.focus({ preventScroll: true });
  element.scrollIntoView({
    block: "nearest",
    inline: "nearest",
    behavior: reducedMotion() ? "instant" : "smooth",
  });
}

/** Enfoca el contenido de la pantalla, o nada si todavía se está cargando. */
export function focusContent(): boolean {
  // Las acciones de la cabecera (actualizar, fijar) no son el destino natural.
  const target = reachable().find(
    (element) => element.closest("main") !== null && element.closest("header") === null,
  );
  if (target) focusElement(target);
  return target !== undefined;
}

export function focusFirst(): boolean {
  if (focusContent()) return true;
  const all = reachable();
  const target = all.find((element) => element.hasAttribute(START)) ?? all[0];
  if (target) focusElement(target);
  return target !== undefined;
}

export function focusById(id: string): boolean {
  const element = reachable().find((candidate) => candidate.getAttribute(NAV) === id);
  if (element) focusElement(element);
  return element !== undefined;
}

export function focusedId(): string | null {
  return document.activeElement?.getAttribute(NAV) ?? null;
}

const zoneOf = (element: Element) => element.closest(`[${ZONE}]`);

function pick(
  from: Element,
  candidates: readonly HTMLElement[],
  direction: Direction,
  crossing: boolean,
): HTMLElement | undefined {
  const boxes = candidates.map((element) => element.getBoundingClientRect());
  return candidates[nearest(from.getBoundingClientRect(), boxes, direction, crossing)];
}

function cross(
  from: HTMLElement,
  all: readonly HTMLElement[],
  direction: Direction,
): HTMLElement | undefined {
  const zone = zoneOf(from);
  if (!zone) return undefined;
  const box = zone.getBoundingClientRect();
  const outside = all.filter((element) => {
    const other = zoneOf(element);
    return other !== null && other !== zone && facing(box, other.getBoundingClientRect(), direction);
  });
  const target = pick(from, outside, direction, true);
  const entered = target && zoneOf(target);
  if (!entered) return undefined;
  const fromId = from.getAttribute(NAV);
  const zoneName = zone.getAttribute(ZONE);
  if (fromId && zoneName) remembered.set(zoneName, fromId);
  const siblings = outside.filter((element) => zoneOf(element) === entered);
  const last = remembered.get(entered.getAttribute(ZONE) ?? "");
  return (
    siblings.find((element) => element.matches(CURRENT)) ??
    siblings.find((element) => element.getAttribute(NAV) === last) ??
    target
  );
}

export function move(direction: Direction): boolean {
  const current = document.activeElement;
  const all = reachable();
  if (!(current instanceof HTMLElement) || !all.includes(current)) return focusFirst();
  const zone = zoneOf(current);
  const inside = all.filter((element) => element !== current && zoneOf(element) === zone);
  const target = pick(current, inside, direction, false) ?? cross(current, all, direction);
  if (target) focusElement(target);
  return target !== undefined;
}
