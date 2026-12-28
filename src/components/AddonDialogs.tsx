import { Check, FolderOpen } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { AddonDialog, DialogOption, FormAnswer } from "@/types";
import { AddonForm } from "./AddonForm";
import { Artwork } from "./Artwork";
import { Dialog } from "./Dialog";
import { Button } from "./ui";

/** Las preguntas de uno o varios tipos. */
type Kind<K extends AddonDialog["kind"]> = AddonDialog & { kind: K };
type Answer = (value: number | number[] | string | FormAnswer | null) => void;

/** Lo que preguntan los addons, de una en una y encima de todo lo demás. */
export function AddonDialogs() {
  const dialog = useApp((state) => state.dialogs[0]);
  const remove = useApp((state) => state.removeDialog);
  if (!dialog) return null;
  const answer: Answer = (value) => {
    remove(dialog.id);
    void api.answerDialog(dialog.id, value).catch(() => undefined);
  };
  return <Question key={dialog.id} dialog={dialog} answer={answer} />;
}

function Question({ dialog, answer }: { dialog: AddonDialog; answer: Answer }) {
  const autoclose = "autoclose" in dialog ? dialog.autoclose : 0;
  const latest = useRef(answer);
  useEffect(() => {
    latest.current = answer;
  });
  useEffect(() => {
    if (autoclose <= 0) return;
    const timer = setTimeout(() => latest.current(null), autoclose);
    return () => clearTimeout(timer);
  }, [autoclose]);
  return (
    <Dialog label={dialog.title || "Pregunta del addon"} onClose={() => answer(null)}>
      <div className="grid size-full place-items-center bg-night/75 p-6">
        <Body dialog={dialog} answer={answer} />
      </div>
    </Dialog>
  );
}

function Body({ dialog, answer }: { dialog: AddonDialog; answer: Answer }) {
  switch (dialog.kind) {
    case "ok":
    case "text":
      return <Text dialog={dialog} answer={answer} />;
    case "confirm":
      return <Confirm dialog={dialog} answer={answer} />;
    case "select":
      return <Select dialog={dialog} answer={answer} />;
    case "multiselect":
      return <MultiSelect dialog={dialog} answer={answer} />;
    case "input":
      return <Input dialog={dialog} answer={answer} />;
    case "browse":
      return <Browse dialog={dialog} answer={answer} />;
    case "form":
      return <AddonForm dialog={dialog} onAnswer={answer} />;
  }
}

export function Panel({
  title,
  actions,
  wide = false,
  children,
}: {
  title: string;
  actions?: ReactNode;
  wide?: boolean;
  children?: ReactNode;
}) {
  return (
    <div
      className={`flex max-h-full w-full flex-col overflow-hidden rounded-card bg-panel shadow-[0_1.5rem_4rem_rgb(0_0_0/0.6)] ${wide ? "h-[46rem] max-w-[62rem]" : "max-w-[36rem]"}`}
    >
      {title && (
        <h2 className="shrink-0 px-7 pt-6 pb-1 text-xl font-semibold tracking-tight text-balance">
          {title}
        </h2>
      )}
      {children}
      {actions && (
        <div className="flex shrink-0 flex-wrap justify-end gap-3 px-7 pt-4 pb-6">{actions}</div>
      )}
    </div>
  );
}

function Text({ dialog, answer }: { dialog: Kind<"ok" | "text">; answer: Answer }) {
  const text = useRef<HTMLDivElement>(null);
  // Solo hay un botón: las flechas mueven el texto.
  const scroll = (event: KeyboardEvent) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    text.current?.scrollBy({ top: step * 80 });
  };
  return (
    <Panel
      title={dialog.title}
      actions={
        <Button nav="dialog:ok" tone="primary" onKeyDown={scroll} onClick={() => answer(0)}>
          {dialog.kind === "ok" ? "Entendido" : "Cerrar"}
        </Button>
      }
    >
      <Prose ref={text}>{dialog.text}</Prose>
    </Panel>
  );
}

function Prose({ children, ref }: { children: string; ref?: React.Ref<HTMLDivElement> }) {
  if (!children) return null;
  return (
    <div
      ref={ref}
      className="min-h-0 overflow-y-auto px-7 pt-2 leading-relaxed whitespace-pre-line text-ink/80 select-text"
    >
      {children}
    </div>
  );
}

function Confirm({ dialog, answer }: { dialog: Kind<"confirm">; answer: Answer }) {
  return (
    <Panel
      title={dialog.title}
      actions={
        <>
          {dialog.custom && (
            <Button nav="dialog:custom" tone="quiet" onClick={() => answer(2)}>
              {dialog.custom}
            </Button>
          )}
          <Button nav="dialog:no" data-nav-start="" onClick={() => answer(0)}>
            {dialog.no || "No"}
          </Button>
          <Button nav="dialog:yes" tone="primary" onClick={() => answer(1)}>
            {dialog.yes || "Sí"}
          </Button>
        </>
      }
    >
      <Prose>{dialog.text}</Prose>
    </Panel>
  );
}

/** Lista de opciones. La elegida, o la primera, recibe el foco. */
export function OptionList({
  options,
  selected,
  marks,
  onPick,
}: {
  options: readonly DialogOption[];
  selected: readonly number[];
  marks: "one" | "many";
  onPick: (index: number) => void;
}) {
  const [start] = useState(() => selected[0] ?? 0);
  return (
    <ul className="min-h-0 overflow-y-auto px-3 py-3">
      {options.map((option, index) => {
        const chosen = selected.includes(index);
        return (
          <li key={index}>
            <button
              type="button"
              {...(marks === "many" && { role: "checkbox", "aria-checked": chosen })}
              data-nav={`option:${index}`}
              {...(index === start && { "data-nav-start": "" })}
              onClick={() => onPick(index)}
              className="flex min-h-12 w-full items-center gap-4 rounded-control px-4 py-2 text-left transition-colors duration-150 hover:bg-raised focus-visible:bg-raised focus-visible:-outline-offset-3"
            >
              {marks === "many" && (
                <span
                  className={`grid size-5 shrink-0 place-items-center rounded-[0.3rem] ${chosen ? "bg-accent text-on-accent" : "bg-raised-hover"}`}
                >
                  {chosen && <Check className="size-3.5" strokeWidth={3} aria-hidden />}
                </span>
              )}
              {option.image && (
                <Artwork
                  source={option.image}
                  fit="contain"
                  className="size-11 shrink-0 rounded-control bg-transparent"
                />
              )}
              <span className="min-w-0 flex-1">
                <span className="block leading-snug">{option.label}</span>
                {option.detail && (
                  <span className="block text-[0.85rem] leading-snug text-muted">
                    {option.detail}
                  </span>
                )}
              </span>
              {marks === "one" && chosen && (
                <Check className="size-5 shrink-0 text-accent" strokeWidth={2.4} aria-label="Actual" />
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function Select({ dialog, answer }: { dialog: Kind<"select">; answer: Answer }) {
  return (
    <Panel
      title={dialog.title || "Elige una opción"}
      actions={
        <Button nav="dialog:cancel" tone="quiet" onClick={() => answer(null)}>Cancelar</Button>
      }
    >
      <OptionList options={dialog.options} selected={dialog.selected} marks="one" onPick={answer} />
    </Panel>
  );
}

function MultiSelect({ dialog, answer }: { dialog: Kind<"multiselect">; answer: Answer }) {
  const [selected, setSelected] = useState(dialog.selected);
  const toggle = (index: number) =>
    setSelected((current) =>
      current.includes(index)
        ? current.filter((other) => other !== index)
        : [...current, index].sort((a, b) => a - b),
    );
  return (
    <Panel
      title={dialog.title || "Elige las que quieras"}
      actions={
        <>
          <Button nav="dialog:cancel" tone="quiet" onClick={() => answer(null)}>Cancelar</Button>
          <Button nav="dialog:ok" tone="primary" onClick={() => answer(selected)}>Aceptar</Button>
        </>
      }
    >
      <OptionList options={dialog.options} selected={selected} marks="many" onPick={toggle} />
    </Panel>
  );
}

export const FIELD =
  "h-11 min-w-0 rounded-control bg-raised px-4 select-text placeholder:text-muted/70 disabled:opacity-40";

function Input({ dialog, answer }: { dialog: Kind<"input">; answer: Answer }) {
  const [value, setValue] = useState(dialog.value);
  const form = useId();
  return (
    <Panel
      title={dialog.title || "Escribe el texto"}
      actions={
        <>
          <Button nav="dialog:cancel" tone="quiet" onClick={() => answer(null)}>Cancelar</Button>
          <Button nav="dialog:ok" tone="primary" onClick={() => answer(value)}>Aceptar</Button>
        </>
      }
    >
      <form
        id={form}
        className="px-7 pt-4"
        onSubmit={(event) => {
          event.preventDefault();
          answer(value);
        }}
      >
        <input
          type={dialog.mode === "password" ? "password" : "text"}
          inputMode={dialog.mode === "number" ? "decimal" : "text"}
          aria-label={dialog.title || "Texto"}
          data-nav="dialog:input"
          data-nav-start=""
          autoComplete="off"
          spellCheck={false}
          value={value}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setValue(event.target.value)}
          className={`w-full ${FIELD}`}
        />
      </form>
    </Panel>
  );
}

function Browse({ dialog, answer }: { dialog: Kind<"browse">; answer: Answer }) {
  const [value, setValue] = useState(dialog.value);
  const folder = dialog.mode === "folder";
  const pick = async () => {
    const chosen = await api.pickPath(folder).catch(() => null);
    if (chosen !== null) setValue(chosen);
  };
  return (
    <Panel
      title={dialog.title || (folder ? "Elige una carpeta" : "Elige un archivo")}
      actions={
        <>
          <Button nav="dialog:cancel" tone="quiet" onClick={() => answer(null)}>Cancelar</Button>
          <Button
            nav="dialog:ok"
            tone="primary"
            disabled={value.trim() === ""}
            onClick={() => answer(value.trim())}
          >
            Aceptar
          </Button>
        </>
      }
    >
      <div className="flex gap-3 px-7 pt-4">
        <input
          type="text"
          aria-label="Ruta"
          data-nav="dialog:input"
          spellCheck={false}
          value={value}
          onChange={(event) => setValue(event.target.value)}
          className={`flex-1 ${FIELD}`}
        />
        <Button
          nav="dialog:pick"
          data-nav-start=""
          icon={FolderOpen}
          className="h-11"
          onClick={() => void pick()}
        >
          Examinar
        </Button>
      </div>
    </Panel>
  );
}
