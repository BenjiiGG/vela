import type { LucideIcon } from "lucide-react";
import type { ComponentPropsWithRef, ReactNode } from "react";

type ButtonProps = Omit<ComponentPropsWithRef<"button">, "type"> & {
  /** Clave de foco: permite volver aquí al regresar a la pantalla. */
  nav?: string;
  tone?: "primary" | "secondary" | "quiet";
  icon?: LucideIcon;
};

const TONES = {
  primary: "bg-ink text-night hover:bg-white",
  secondary: "bg-raised text-ink hover:bg-raised-hover",
  quiet: "text-muted hover:bg-raised hover:text-ink",
} as const;

export function Button({
  nav = "",
  tone = "secondary",
  icon: Icon,
  className = "",
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      type="button"
      data-nav={nav}
      className={`inline-flex h-10 shrink-0 items-center justify-center gap-2 rounded-control px-4 text-[0.9rem] font-medium whitespace-nowrap transition-colors duration-150 disabled:pointer-events-none disabled:opacity-40 ${TONES[tone]} ${className}`}
      {...rest}
    >
      {Icon && <Icon className="size-[1.1rem] shrink-0" strokeWidth={2} aria-hidden />}
      {children}
    </button>
  );
}

export function IconButton({
  label,
  icon: Icon,
  nav = "",
  active = false,
  className = "",
  ...rest
}: Omit<ComponentPropsWithRef<"button">, "type" | "children"> & {
  label: string;
  icon: LucideIcon;
  nav?: string;
  active?: boolean;
}) {
  return (
    <button
      type="button"
      data-nav={nav}
      aria-label={label}
      title={label}
      className={`grid size-10 shrink-0 place-items-center rounded-control transition-colors duration-150 hover:bg-raised-hover disabled:pointer-events-none disabled:opacity-40 ${active ? "text-accent" : "text-ink"} ${className}`}
      {...rest}
    >
      <Icon className="size-5" strokeWidth={1.9} aria-hidden />
    </button>
  );
}

export function Message({
  title,
  children,
  actions,
}: {
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <div className="max-w-[36rem] py-10">
      <h2 className="text-xl font-semibold tracking-tight">{title}</h2>
      {children && <p className="mt-2 leading-relaxed text-pretty text-muted">{children}</p>}
      {actions && <div className="mt-6 flex flex-wrap gap-3">{actions}</div>}
    </div>
  );
}

export function PageTitle({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <header className="mb-7 flex min-h-10 items-center justify-between gap-6">
      <h1 className="truncate text-[2rem] leading-tight font-semibold tracking-[-0.025em]">
        {children}
      </h1>
      {aside && <div className="flex shrink-0 items-center gap-2">{aside}</div>}
    </header>
  );
}
