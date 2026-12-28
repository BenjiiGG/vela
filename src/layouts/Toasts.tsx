import { AnimatePresence, m } from "motion/react";
import { useApp } from "@/stores/app";

export function Toasts() {
  const toasts = useApp((state) => state.toasts);
  const dismiss = useApp((state) => state.dismiss);
  return (
    <div
      aria-live="polite"
      className="pointer-events-none fixed inset-x-0 bottom-24 z-50 flex flex-col items-center gap-2"
    >
      <AnimatePresence>
        {toasts.map((toast) => (
          <m.button
            key={toast.id}
            type="button"
            layout
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.18 }}
            onClick={() => dismiss(toast.id)}
            className={`pointer-events-auto max-w-[36rem] rounded-control bg-raised px-5 py-3 text-left text-[0.92rem] leading-snug shadow-[0_0.5rem_2rem_rgb(0_0_0/0.5)] ${toast.tone === "error" ? "text-danger" : "text-ink"}`}
          >
            {toast.message}
          </m.button>
        ))}
      </AnimatePresence>
    </div>
  );
}
