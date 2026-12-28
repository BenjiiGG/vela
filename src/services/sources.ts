export interface SourceLabel {
  name: string;
  /** Calidad, idioma, tamaño... en el orden en que los da el addon. */
  facts: string[];
}

const tidy = (text: string): string =>
  text
    // Alfa separa las unidades (`2,9 G·B`) para que Kodi no las interprete.
    .replace(/\b([KMGT])·(B)\b/g, "$1$2")
    .replace(/^['"]|['"]$/g, "")
    .replace(/^\*[*\s-]*|[*\s-]*\*$/g, "")
    .trim();

/** Separa «Servidor [1080p] [CAST]» en el nombre y sus datos. */
export function describeSource(title: string): SourceLabel {
  const facts: string[] = [];
  let rest = title;
  for (;;) {
    // De dentro afuera, por si hay corchetes anidados.
    const next = rest.replace(/\[([^[\]]*)\]/g, (_, inner: string) => {
      const fact = tidy(inner);
      // «?» es que Alfa no ha comprobado el enlace: no dice nada.
      if (fact !== "" && fact !== "?") facts.push(fact);
      return " ";
    });
    if (next === rest) break;
    rest = next;
  }
  const name = tidy(rest.replace(/\s+/g, " ").trim());
  if (name !== "") return { name, facts };
  const [first = title, ...others] = facts;
  return { name: first, facts: others };
}
