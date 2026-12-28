import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { AddonDialogs } from "@/components/AddonDialogs";
import { focusById, focusContent } from "@/services/focus";
import { SCROLLER, type Visit, useVisit } from "@/stores/navigation";
import { Player } from "./Player";
import { ProgressNotice } from "./ProgressNotice";
import { Sidebar } from "./Sidebar";
import { Toasts } from "./Toasts";

/** Margen para recolocar una pantalla visitada y para que cargue una nueva. */
const RESTORE_FOR = 2500;
const LOAD_FOR = 60_000;
/** Mientras un addon responde basta con mirar de vez en cuando. */
const EAGER_FOR = 500;
const SLOW_EVERY = 120;

/**
 * Al volver a una pantalla la deja como estaba. El contenido puede tardar unos
 * fotogramas en montarse, así que lo intenta hasta que lo consigue o hasta que
 * el usuario hace algo.
 */
function useRestoredPosition(visit: Visit): void {
  useLayoutEffect(() => {
    const scroller = document.getElementById(SCROLLER);
    if (scroller) scroller.scrollTop = visit.scroll;
  }, [visit.key, visit.scroll]);

  const latest = useRef(visit);
  useEffect(() => {
    latest.current = visit;
  });
  useEffect(() => {
    const { focus, scroll } = latest.current;
    const start = performance.now();
    let timer = 0;
    const stop = () => clearTimeout(timer);
    const attempt = () => {
      const scroller = document.getElementById(SCROLLER);
      const active = document.activeElement;
      const onSidebar = active?.closest("nav") != null;
      if (scroller && scroller.scrollTop !== scroll) scroller.scrollTop = scroll;
      const placed = scroller === null || Math.abs(scroller.scrollTop - scroll) < 2;
      if (placed && focus !== null && focusById(focus)) return;
      // Pantalla nueva: el foco va al contenido salvo que venga del menú.
      if (focus === null && (onSidebar || focusContent())) return;
      const elapsed = performance.now() - start;
      if (elapsed < (focus === null ? LOAD_FOR : RESTORE_FOR)) {
        timer = window.setTimeout(attempt, elapsed < EAGER_FOR ? 16 : SLOW_EVERY);
      }
    };
    timer = window.setTimeout(attempt);
    const signals = ["keydown", "wheel", "pointerdown"] as const;
    for (const signal of signals) window.addEventListener(signal, stop, { once: true });
    return () => {
      stop();
      for (const signal of signals) window.removeEventListener(signal, stop);
    };
  }, [visit.key]);
}

export function Shell({ children }: { children: ReactNode }) {
  const visit = useVisit();
  useRestoredPosition(visit);
  return (
    <div className="flex h-full flex-col [--gutter:2.5rem] [--page-top:2.25rem]">
      <div className="behind-video flex min-h-0 flex-1 flex-col">
        <ProgressNotice />
        <div className="flex min-h-0 flex-1">
          <Sidebar />
          <main
            data-zone="main"
            id={SCROLLER}
            className="min-w-0 flex-1 overflow-x-hidden overflow-y-auto scroll-py-8"
          >
            <div key={visit.key} className="min-h-full px-(--gutter) pt-(--page-top) pb-16">
              {children}
            </div>
          </main>
        </div>
      </div>
      <Player />
      <AddonDialogs />
      <Toasts />
    </div>
  );
}
