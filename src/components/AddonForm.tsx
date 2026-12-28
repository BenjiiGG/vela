import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";
import { holds } from "@/services/conditions";
import type { AddonDialog, FormAnswer, FormField } from "@/types";
import { FIELD, OptionList, Panel } from "./AddonDialogs";
import { Dialog } from "./Dialog";
import { Setting, Toggle } from "./fields";
import { Button } from "./ui";

type Values = FormAnswer["values"];

/** Pantalla de ajustes de un addon. No se guarda nada hasta pulsar «Guardar». */
export function AddonForm({
  dialog,
  onAnswer,
}: {
  dialog: Extract<AddonDialog, { kind: "form" }>;
  onAnswer: (answer: FormAnswer) => void;
}) {
  const { fields, extra } = dialog;
  const [changes, setChanges] = useState<Values>({});
  const visible = fields.map((field, index) => holds(field.visible, index, fields, changes));
  const sections = [
    ...new Set(fields.filter((field, index) => visible[index] && field.type !== "separator").map((field) => field.section)),
  ];
  const [selected, setSelected] = useState(sections[0] ?? "");
  const finish = (action: string) => onAnswer({ action, values: changes });
  return (
    <Panel
      wide
      title={dialog.title}
      actions={
        <>
          {extra && (
            <Button nav="form:extra" tone="quiet" className="mr-auto" onClick={() => finish("extra")}>
              {extra}
            </Button>
          )}
          <Button nav="form:cancel" onClick={() => onAnswer({ action: "cancel", values: {} })}>
            Cancelar
          </Button>
          <Button nav="form:ok" tone="primary" onClick={() => finish("ok")}>Guardar</Button>
        </>
      }
    >
      <div className="flex min-h-0 flex-1 gap-6 px-7 pt-4">
        {sections.length > 1 && (
          <div
            role="tablist"
            aria-label="Categorías"
            aria-orientation="vertical"
            className="-ml-3 flex w-48 shrink-0 flex-col gap-1 overflow-y-auto pr-1 pb-2"
          >
            {sections.map((section) => (
              <button
                key={section}
                type="button"
                role="tab"
                aria-selected={section === selected}
                data-nav={`form-section:${section}`}
                onClick={() => setSelected(section)}
                className={`min-h-10 rounded-control px-3 py-2 text-left text-[0.92rem] leading-snug font-medium focus-visible:-outline-offset-3 ${section === selected ? "bg-raised text-ink" : "text-muted hover:text-ink"}`}
              >
                {section || "General"}
              </button>
            ))}
          </div>
        )}
        <div className="-mr-4 min-w-0 flex-1 overflow-y-auto pr-4 pb-2">
          {fields.map((field, index) => {
            if (!visible[index] || field.section !== selected) return null;
            return (
              <Field
                key={field.id ?? index}
                field={field}
                value={(field.id !== null ? changes[field.id] : undefined) ?? field.value ?? ""}
                enabled={holds(field.enabled, index, fields, changes)}
                onChange={(value) => {
                  if (field.id !== null) {
                    const id = field.id;
                    setChanges((current) => ({ ...current, [id]: value }));
                  }
                }}
                onAction={finish}
              />
            );
          })}
        </div>
      </div>
    </Panel>
  );
}

function Field({
  field,
  value,
  enabled,
  onChange,
  onAction,
}: {
  field: FormField;
  value: boolean | number | string;
  enabled: boolean;
  onChange: (value: boolean | number | string) => void;
  onAction: (id: string) => void;
}) {
  const id = useId();
  const { label } = field;
  switch (field.type) {
    case "separator":
      return label ? <h3 className="pt-6 pb-1 font-semibold tracking-tight">{label}</h3> : null;
    case "label":
      return <p className="py-3 text-[0.92rem] leading-relaxed text-muted">{label}</p>;
    case "bool":
      return (
        <Toggle label={label} checked={value === true} disabled={!enabled} onChange={onChange} />
      );
    case "action":
      return (
        <Setting label={label}>
          <Button nav={`field:${label}`} disabled={!enabled} onClick={() => onAction(field.id ?? "")}>
            Abrir
          </Button>
        </Setting>
      );
    case "list":
      return (
        <Setting label={label}>
          <ListField
            label={label}
            options={field.options ?? []}
            value={Number(value)}
            disabled={!enabled}
            onChange={onChange}
          />
        </Setting>
      );
    default:
      return (
        <Setting label={label} labelFor={id}>
          <input
            id={id}
            type={field.type === "password" ? "password" : field.type === "number" ? "number" : "text"}
            {...(field.min != null && { min: field.min })}
            {...(field.max != null && { max: field.max })}
            data-nav={`field:${label}`}
            autoComplete="off"
            spellCheck={false}
            disabled={!enabled}
            value={String(value)}
            onChange={(event) => onChange(event.target.value)}
            className={`w-64 shrink-0 ${FIELD}`}
          />
        </Setting>
      );
  }
}

function ListField({
  label,
  options,
  value,
  disabled,
  onChange,
}: {
  label: string;
  options: readonly string[];
  value: number;
  disabled: boolean;
  onChange: (index: number) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        nav={`field:${label}`}
        disabled={disabled}
        aria-haspopup="dialog"
        className="max-w-72"
        onClick={() => setOpen(true)}
      >
        <span className="truncate">{options[value] ?? "Elegir"}</span>
        <ChevronDown className="size-4 shrink-0 text-muted" aria-hidden />
      </Button>
      {open && (
        <Dialog label={label} onClose={() => setOpen(false)}>
          <div className="grid size-full place-items-center bg-night/60 p-6">
            <Panel title={label}>
              <OptionList
                options={options.map((option) => ({ label: option, detail: "", image: "" }))}
                selected={[value]}
                marks="one"
                onPick={(index) => {
                  onChange(index);
                  setOpen(false);
                }}
              />
            </Panel>
          </div>
        </Dialog>
      )}
    </>
  );
}
