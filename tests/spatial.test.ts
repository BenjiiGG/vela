import { afterEach, describe, expect, it, vi } from "vitest";
import { NAV, ZONE, focusById, focusedId, move } from "@/services/focus";
import { type Box, nearest } from "@/services/spatial";

const box = (left: number, top: number, width = 100, height = 100): Box => ({
  left, top, right: left + width, bottom: top + height,
});

describe("navegación espacial", () => {
  const origin = box(200, 200);

  it("elige el vecino más cercano en cada dirección", () => {
    const around = [box(200, 50), box(200, 350), box(50, 200), box(350, 200)];
    expect(nearest(origin, around, "up")).toBe(0);
    expect(nearest(origin, around, "down")).toBe(1);
    expect(nearest(origin, around, "left")).toBe(2);
    expect(nearest(origin, around, "right")).toBe(3);
  });

  it("en horizontal no salta a otra fila", () => {
    expect(nearest(origin, [box(350, 400)], "right")).toBe(-1);
    expect(nearest(origin, [box(350, 400)], "right", true)).toBe(0);
  });

  it("al bajar prefiere lo que tiene debajo antes que lo que está de lado", () => {
    expect(nearest(origin, [box(600, 320), box(210, 360)], "down")).toBe(1);
  });

  it("entre iguales gana el alineado", () => {
    expect(nearest(origin, [box(120, 350), box(200, 350)], "down")).toBe(1);
  });

  it("devuelve -1 si no hay nada en esa dirección", () => {
    expect(nearest(origin, [box(200, 350)], "up")).toBe(-1);
    expect(nearest(origin, [], "down")).toBe(-1);
  });
});

describe("cruce entre zonas", () => {
  /** Monta zonas con medidas fijas: jsdom no maqueta. */
  function mount(zones: Record<string, { box: Box; items: Record<string, Box> }>) {
    Element.prototype.scrollIntoView = () => undefined;
    const place = (element: Element, value: Box) => {
      const rect = { ...value } as DOMRect;
      element.getBoundingClientRect = () => rect;
      element.getClientRects = () => [rect] as unknown as DOMRectList;
    };
    for (const [name, { box: zoneBox, items }] of Object.entries(zones)) {
      const zone = document.body.appendChild(document.createElement("div"));
      zone.setAttribute(ZONE, name);
      place(zone, zoneBox);
      for (const [id, itemBox] of Object.entries(items)) {
        const button = zone.appendChild(document.createElement("button"));
        button.setAttribute(NAV, id);
        place(button, itemBox);
      }
    }
  }
  const press = (...directions: Parameters<typeof move>[0][]) =>
    directions.map((direction) => (move(direction), focusedId()));

  afterEach(() => {
    document.body.replaceChildren();
    vi.restoreAllMocks();
  });

  const layout = () => {
    mount({
      sidebar: { box: box(0, 0, 60, 800), items: { inicio: box(10, 80, 40, 40), ajustes: box(10, 700, 40, 40) } },
      main: { box: box(60, 0, 1000, 800), items: { ver: box(100, 350), info: box(210, 350), carta: box(100, 500) } },
      player: { box: box(0, 800, 1060, 80), items: { pausa: box(400, 820, 40, 40) } },
    });
    document.querySelector(`[${NAV}=inicio]`)?.setAttribute("aria-current", "page");
  };

  it("sale de la barra lateral aunque no haya nada a su altura", () => {
    layout();
    focusById("inicio");
    expect(press("right")).toEqual(["ver"]);
  });

  it("al volver recuerda dónde estaba y entra en la sección actual", () => {
    layout();
    focusById("carta");
    expect(press("left", "down", "right")).toEqual(["inicio", "ajustes", "carta"]);
  });

  it("baja al reproductor, no a la barra lateral, y vuelve a subir", () => {
    layout();
    focusById("ver");
    expect(press("down", "down", "up")).toEqual(["carta", "pausa", "carta"]);
  });
});
