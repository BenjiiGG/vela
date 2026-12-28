import { type ReactNode, useEffect, useRef } from "react";
import { CLOSE_TRAP } from "@/hooks/useKeyboard";
import { focusFirst } from "@/services/focus";

/** Cuadro que retiene el foco y lo devuelve a su sitio al cerrarse. */
export function Dialog({
  label,
  onClose,
  children,
}: {
  label: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });
  useEffect(() => {
    const element = panel.current;
    const previous = document.activeElement;
    const onCloseRequest = () => close.current();
    element?.addEventListener(CLOSE_TRAP, onCloseRequest);
    focusFirst();
    return () => {
      element?.removeEventListener(CLOSE_TRAP, onCloseRequest);
      if (previous instanceof HTMLElement) previous.focus({ preventScroll: true });
    };
  }, []);
  return (
    <div
      ref={panel}
      data-nav-trap=""
      role="dialog"
      aria-modal
      aria-label={label}
      className="fixed inset-0 z-40"
    >
      {children}
    </div>
  );
}
