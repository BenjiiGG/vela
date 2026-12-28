import { describe, expect, it } from "vitest";
import { describeSource } from "@/services/sources";

describe("nombre y datos de una fuente", () => {
  it("separa lo que va entre corchetes", () => {
    expect(describeSource("Servidor A [1080p][CAST]")).toEqual({
      name: "Servidor A", facts: ["1080p", "CAST"],
    });
  });

  it("entiende las etiquetas de Alfa", () => {
    expect(
      describeSource("[?] [Torrent] [Bluray 720p] ['CAST'] [2,90 G·B (Título) Magnet]"),
    ).toEqual({ name: "Torrent", facts: ["Bluray 720p", "CAST", "2,90 GB (Título) Magnet"] });
    expect(describeSource("**- Buscar Trailer -**")).toEqual({ name: "Buscar Trailer", facts: [] });
  });

  it("nunca se queda sin nombre", () => {
    expect(describeSource("[?]").name).toBe("[?]");
    expect(describeSource("Plan B")).toEqual({ name: "Plan B", facts: [] });
  });
});
