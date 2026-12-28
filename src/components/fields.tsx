import { type ReactNode, useId } from "react";

export function Setting({
  label,
  hint,
  labelFor,
  children,
}: {
  label: string;
  hint?: string;
  labelFor?: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex min-h-18 items-center justify-between gap-8 border-b border-line py-3.5">
      <div className="min-w-0">
        <label htmlFor={labelFor} className="font-medium">{label}</label>
        {hint && <p className="mt-0.5 text-[0.86rem] leading-snug text-pretty text-muted">{hint}</p>}
      </div>
      {children}
    </div>
  );
}

export function Toggle({
  label,
  hint,
  checked,
  disabled = false,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <Setting label={label} labelFor={id} {...(hint && { hint })}>
      <Switch
        id={id}
        nav={`toggle:${label}`}
        checked={checked}
        disabled={disabled}
        onChange={onChange}
      />
    </Setting>
  );
}

export function Choice<T extends string | number>({
  label,
  hint,
  value,
  options,
  onChange,
}: {
  label: string;
  hint?: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  return (
    <Setting label={label} {...(hint && { hint })}>
      <div role="radiogroup" aria-label={label} className="flex shrink-0 gap-1 rounded-control bg-panel p-1">
        {options.map(([option, name]) => (
          <button
            key={option}
            type="button"
            role="radio"
            aria-checked={option === value}
            data-nav={`choice:${label}:${option}`}
            onClick={() => onChange(option)}
            className={`h-8 rounded-[0.3rem] px-3 text-[0.86rem] font-medium whitespace-nowrap transition-colors duration-150 ${option === value ? "bg-raised-hover text-ink" : "text-muted hover:text-ink"}`}
          >
            {name}
          </button>
        ))}
      </div>
    </Setting>
  );
}

export function Switch({
  nav,
  checked,
  onChange,
  ...rest
}: {
  nav: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  id?: string;
  disabled?: boolean;
  title?: string;
  "aria-label"?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      data-nav={nav}
      onClick={() => onChange(!checked)}
      className={`h-6 w-11 shrink-0 rounded-full p-0.5 transition-colors duration-150 disabled:opacity-40 ${checked ? "bg-accent" : "bg-raised-hover"}`}
      {...rest}
    >
      <span
        className={`block size-5 rounded-full bg-ink transition-transform duration-150 ${checked ? "translate-x-5" : ""}`}
      />
    </button>
  );
}
