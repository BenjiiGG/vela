import { useEffect } from "react";
import { api } from "@/services/api";
import { backend } from "@/services/backend";
import { move, topTrap } from "@/services/focus";
import type { Direction } from "@/services/spatial";
import { useApp } from "@/stores/app";
import { useNavigation } from "@/stores/navigation";

const ARROWS: Record<string, Direction> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
};

/** Lo dispara Escape cuando hay un cuadro abierto. */
export const CLOSE_TRAP = "vela:close";

export function goBack(): void {
  const trap = topTrap();
  if (trap) trap.dispatchEvent(new CustomEvent(CLOSE_TRAP));
  else useNavigation.getState().back();
}

export function togglePause(): boolean {
  const { status } = useApp.getState().playback;
  if (status !== "playing" && status !== "paused") return false;
  void api.player({ type: "togglePause" }).catch(() => undefined);
  return true;
}

const isTextField = (target: EventTarget | null): target is HTMLInputElement =>
  target instanceof HTMLInputElement && target.type !== "range" && target.type !== "checkbox";

const isAdjustable = (target: EventTarget | null) =>
  target instanceof HTMLSelectElement ||
  (target instanceof HTMLInputElement && target.type === "range");

function onKeyDown(event: KeyboardEvent): void {
  if (event.defaultPrevented || event.isComposing) return;
  const { target, key } = event;
  if (event.ctrlKey && key.toLowerCase() === "k") {
    event.preventDefault();
    const { stack, open } = useNavigation.getState();
    if (stack.at(-1)?.route.name !== "search") open({ name: "search" });
    else document.querySelector<HTMLInputElement>("input[type=search]")?.focus();
    return;
  }
  if (event.ctrlKey || event.altKey || event.metaKey) return;

  const direction = ARROWS[key];
  if (direction) {
    const sideways = direction === "left" || direction === "right";
    // Dentro de un campo, izquierda y derecha son del propio campo.
    if ((isTextField(target) || isAdjustable(target)) && sideways) return;
    if (move(direction)) event.preventDefault();
    return;
  }
  if (key === "Escape" || key === "BrowserBack") {
    event.preventDefault();
    goBack();
    return;
  }
  if (isTextField(target)) return;
  if (key === "Backspace") {
    event.preventDefault();
    goBack();
  } else if (key === " " && togglePause()) {
    event.preventDefault();
  } else if (key.toLowerCase() === "f" && !event.repeat) {
    event.preventDefault();
    void backend.toggleFullscreen();
  }
}

export function useKeyboard(): void {
  useEffect(() => {
    // Los botones laterales del ratón también vuelven atrás.
    const onMouseUp = (event: MouseEvent) => {
      if (event.button === 3) goBack();
    };
    // Con el espacio reservado para pausar, el botón no debe activarse.
    const onKeyUp = (event: KeyboardEvent) => {
      const { status } = useApp.getState().playback;
      const playing = status === "playing" || status === "paused";
      if (event.key === " " && playing && !isTextField(event.target)) event.preventDefault();
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("mouseup", onMouseUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("mouseup", onMouseUp);
    };
  }, []);
}
