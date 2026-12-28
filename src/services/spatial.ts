export type Direction = "up" | "down" | "left" | "right";

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Cuánto pesa desviarse del eje frente a avanzar por él. */
const SIDEWAYS_COST = 2.5;
/** Al cruzar de zona en horizontal importa la cercanía, no la fila. */
const CROSSING_COST = 0.2;

const gap = (aStart: number, aEnd: number, bStart: number, bEnd: number) =>
  Math.max(0, bStart - aEnd, aStart - bEnd);

/**
 * Índice del candidato más natural en esa dirección, o -1.
 * Un candidato vale si su centro queda más allá del borde del origen.
 * Dentro de una zona, en horizontal no se salta de fila; al cruzar a otra sí.
 */
export function nearest(
  from: Box,
  candidates: readonly Box[],
  direction: Direction,
  crossing = false,
): number {
  const horizontal = direction === "left" || direction === "right";
  const forward = direction === "right" || direction === "down";
  let best = -1;
  let bestCost = Number.POSITIVE_INFINITY;
  candidates.forEach((box, index) => {
    const center = horizontal ? (box.left + box.right) / 2 : (box.top + box.bottom) / 2;
    const edge = horizontal
      ? forward ? from.right : from.left
      : forward ? from.bottom : from.top;
    if (forward ? center <= edge : center >= edge) return;
    const along = horizontal
      ? Math.max(0, forward ? box.left - from.right : from.left - box.right)
      : Math.max(0, forward ? box.top - from.bottom : from.top - box.bottom);
    const across = horizontal
      ? gap(from.top, from.bottom, box.top, box.bottom)
      : gap(from.left, from.right, box.left, box.right);
    if (horizontal && across > 0 && !crossing) return;
    // A igual distancia gana el mejor alineado.
    const alignment = horizontal
      ? Math.abs(box.top - from.top)
      : Math.abs(box.left - from.left);
    const cost =
      along + across * (horizontal ? CROSSING_COST : SIDEWAYS_COST) + alignment * 0.01;
    if (cost < bestCost) {
      best = index;
      bestCost = cost;
    }
  });
  return best;
}

/** Dos zonas son contiguas en un eje si comparten parte del otro. */
export function facing(a: Box, b: Box, direction: Direction): boolean {
  return direction === "left" || direction === "right"
    ? Math.min(a.bottom, b.bottom) > Math.max(a.top, b.top)
    : Math.min(a.right, b.right) > Math.max(a.left, b.left);
}
