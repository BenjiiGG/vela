import { describe, expect, it } from "vitest";
import { readableOn } from "@/hooks/useAppearance";
import { ago, bytes, clock, episodeCode, facts, runtime } from "@/services/format";
import { hasSheet, isGallery, nextEpisode } from "@/services/media";
import { entry, item } from "./helpers";

describe("formato", () => {
  it("duraciones y tiempos", () => {
    expect(runtime(5460)).toBe("1 h 31 min");
    expect(runtime(7200)).toBe("2 h");
    expect(runtime(30)).toBeNull();
    expect(clock(3725)).toBe("1:02:05");
    expect(clock(65)).toBe("1:05");
  });
  it("tamaños y fechas en español", () => {
    expect(bytes(1536 * 1024 * 1024)).toBe("1,5 GB");
    expect(ago(0, 3 * 3_600_000)).toBe("hace 3 horas");
  });
  it("datos de la ficha sin huecos", () => {
    expect(facts(item({ kind: "episode", season: 2, episode: 5, year: 2020 }))).toEqual(["T2 E5", "2020"]);
    expect(episodeCode(item({}))).toBeNull();
  });
});

describe("clasificación", () => {
  it("un episodio reproducible no abre ficha; uno con fuentes, sí", () => {
    expect(hasSheet(item({ kind: "episode", playMode: "open" }))).toBe(false);
    expect(hasSheet(item({ kind: "episode", playMode: "none" }))).toBe(true);
    expect(hasSheet(item({ kind: "folder" }))).toBe(false);
  });
  it("los menús de un addon no se pintan como cartelera", () => {
    const menu = item({ kind: "folder", poster: "C:\\Kodi\\icono.png" });
    const movie = item({ kind: "movie", poster: "https://a.es/p.jpg" });
    expect(isGallery([menu, menu, movie])).toBe(false);
    expect(isGallery([menu, movie, movie])).toBe(true);
    expect(isGallery([])).toBe(false);
  });
  it("el siguiente episodio va tras el último visto", () => {
    const [a, b, c] = ["a", "b", "c"].map((id) => item({ id, kind: "episode" }));
    if (!a || !b || !c) throw new Error("faltan episodios");
    expect(nextEpisode([a, b, c], [])).toBeNull();
    expect(nextEpisode([a, b, c], [entry(b, { watched: true })])).toBe(c);
    expect(nextEpisode([a, b, c], [entry(c, { watched: true })])).toBeNull();
  });
});

it("el texto sobre el acento siempre contrasta", () => {
  expect(readableOn("#8B9DFF")).toBe("#090a0c");
  expect(readableOn("#1A1A80")).toBe("#f5f5f7");
});
