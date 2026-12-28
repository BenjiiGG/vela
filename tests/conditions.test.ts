import { describe, expect, it } from "vitest";
import { holds } from "@/services/conditions";
import type { FormField } from "@/types";

const field = (patch: Partial<FormField>): FormField => ({
  id: "x", type: "bool", label: "", section: "", visible: true, enabled: true, ...patch,
});
const fields = [
  field({ id: "cuenta", value: true }),
  field({ id: "modo", type: "list", value: 1, options: ["Uno", "Dos"], stored: ["a", "b"] }),
  field({ id: "límite", type: "number", value: "5" }),
];
const check = (condition: string, values = {}) => holds(condition, 3, fields, values);

describe("condiciones de los ajustes de Kodi", () => {
  it("compara con el campo a esa distancia", () => {
    expect(check("eq(-3,true)")).toBe(true);
    expect(check("eq(-3,false)")).toBe(false);
    expect(check("!eq(-3,true)")).toBe(false);
    expect(check("gt(-1,4)")).toBe(true);
    expect(check("lt(-1,4)")).toBe(false);
  });

  it("compara las listas por posición o por valor", () => {
    expect(check("eq(-2,1)")).toBe(true);
    expect(check("eq(-2,b)")).toBe(true);
    expect(check("eq(-2,a)")).toBe(false);
  });

  it("usa lo que se acaba de cambiar", () => {
    expect(check("eq(-3,true)", { cuenta: false })).toBe(false);
    expect(check("eq(-2,a)", { modo: 0 })).toBe(true);
  });

  it("combina con «y» y con «o»", () => {
    expect(check("eq(-3,true)+eq(-2,0)")).toBe(false);
    expect(check("eq(-3,true)+eq(-2,0)|gt(-1,1)")).toBe(true);
  });

  it("no esconde un ajuste por algo que no entiende", () => {
    expect(check("System.HasAddon(x)")).toBe(true);
    expect(check("eq(-9,true)")).toBe(true);
    expect(check("system.platform.windows")).toBe(true);
    expect(check("system.platform.android")).toBe(false);
  });
});
