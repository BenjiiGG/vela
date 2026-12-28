import type { Condition, FormField } from "@/types";

type Values = Readonly<Record<string, boolean | number | string>>;

const COMPARISONS: Record<string, (value: string, expected: string) => boolean> = {
  eq: (value, expected) => value.toLowerCase() === expected.toLowerCase(),
  gt: (value, expected) => Number(value) > Number(expected),
  lt: (value, expected) => Number(value) < Number(expected),
};

/** Un campo de lista se compara por su posición o por lo que guarda. */
function known(field: FormField, values: Values): string[] {
  const value = (field.id === null ? undefined : values[field.id]) ?? field.value ?? "";
  const text = String(value);
  const stored = field.type === "list" ? field.stored?.[Number(value)] : undefined;
  return stored === undefined ? [text] : [text, stored];
}

function single(
  text: string,
  position: number,
  fields: readonly FormField[],
  values: Values,
): boolean {
  const condition = text.trim();
  if (condition.startsWith("!")) return !single(condition.slice(1), position, fields, values);
  if (condition === "" || condition === "true") return true;
  if (condition === "false") return false;
  const platform = /^system\.platform\.(\w+)$/i.exec(condition);
  if (platform) return platform[1]?.toLowerCase() === "windows";
  const comparison = /^(eq|gt|lt)\(\s*(-?\d+)\s*,(.*)\)$/i.exec(condition);
  // Lo que no se entiende no debe esconder un ajuste.
  if (!comparison) return true;
  const [, name = "", distance, expected = ""] = comparison;
  const other = fields[position + Number(distance)];
  const compare = COMPARISONS[name.toLowerCase()];
  if (!other || !compare) return true;
  return known(other, values).some((value) => compare(value, expected.trim()));
}

/**
 * Condiciones de los ajustes de Kodi: `eq(-1,true)+!eq(-3,0)`. Los números son
 * la distancia al campo comparado, `+` significa «y», y `|` significa «o».
 */
export function holds(
  condition: Condition,
  position: number,
  fields: readonly FormField[],
  values: Values,
): boolean {
  if (typeof condition === "boolean") return condition;
  return condition
    .split("|")
    .some((group) => group.split("+").every((part) => single(part, position, fields, values)));
}
