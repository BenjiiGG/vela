import { Button } from "@/components/ui";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { AddonProgress } from "@/types";

/** Lo que un addon está haciendo ahora. Manda lo que el usuario espera. */
export const useProgress = (): AddonProgress | undefined =>
  useApp(
    ({ progress }) => progress.findLast((entry) => !entry.background) ?? progress.at(-1),
  );

/** Franja superior con el avance de un addon. */
export function ProgressNotice() {
  const progress = useProgress();
  if (!progress) return null;
  return (
    <div
      role="status"
      data-zone="notice"
      className="relative z-10 border-b border-line bg-panel"
    >
      <div className="flex min-h-14 items-center gap-6 px-(--gutter) py-2">
        <p className="min-w-0 flex-1 truncate text-[0.9rem]">
          <span className="font-medium">{progress.title}</span>
          <span className="ml-3 text-muted">{oneLine(progress.text)}</span>
        </p>
        {!progress.background && (
          <Button nav="progress:cancel" onClick={() => void api.cancelProgress(progress.id)}>
            Cancelar
          </Button>
        )}
      </div>
      <ProgressBar percent={progress.percent} className="absolute inset-x-0 bottom-0 h-0.5" />
    </div>
  );
}

export const oneLine = (text: string): string => text.replace(/\s*\n\s*/g, ", ");

export function ProgressBar({ percent, className = "" }: { percent: number; className?: string }) {
  return (
    <div className={`overflow-hidden ${className}`}>
      {percent > 0 ? (
        <div
          className="h-full rounded-full bg-accent transition-[width] duration-200"
          style={{ width: `${Math.min(100, percent)}%` }}
        />
      ) : (
        <div className="indeterminate h-full w-2/5 rounded-full bg-accent" />
      )}
    </div>
  );
}
