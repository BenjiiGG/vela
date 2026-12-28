import { useEffect } from "react";
import type { Direction } from "@/services/spatial";
import { goBack, togglePause } from "./useKeyboard";

const FIRST_REPEAT = 380;
const NEXT_REPEAT = 130;
const DEADZONE = 0.55;

const ARROWS: Record<Direction, string> = {
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
};

/** Como si se pulsara la tecla. Devuelve si alguien la ha atendido. */
function press(key: string): boolean {
  const target = document.activeElement ?? document.body;
  return !target.dispatchEvent(
    new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
  );
}

/** Botones según el estándar "Standard Gamepad" (A, B, Start). */
const BUTTONS: Record<number, () => void> = {
  0: () => {
    if (!press("Enter")) (document.activeElement as HTMLElement | null)?.click();
  },
  1: goBack,
  9: togglePause,
};

function direction(pad: Gamepad): Direction | null {
  const pressed = (index: number) => pad.buttons[index]?.pressed ?? false;
  const [x = 0, y = 0] = pad.axes;
  if (pressed(12) || y < -DEADZONE) return "up";
  if (pressed(13) || y > DEADZONE) return "down";
  if (pressed(14) || x < -DEADZONE) return "left";
  if (pressed(15) || x > DEADZONE) return "right";
  return null;
}

/** Solo consulta el mando mientras hay uno conectado y la ventana a la vista. */
export function useGamepad(): void {
  useEffect(() => {
    let frame = 0;
    let held: Direction | null = null;
    let repeatAt = 0;
    const down = new Set<number>();

    const poll = (now: number) => {
      const pad = navigator.getGamepads().find((candidate) => candidate !== null);
      if (!pad) {
        frame = 0;
        return;
      }
      if (document.hasFocus()) {
        const next = direction(pad);
        if (next !== held) {
          held = next;
          repeatAt = now + FIRST_REPEAT;
          if (next) press(ARROWS[next]);
        } else if (next && now >= repeatAt) {
          repeatAt = now + NEXT_REPEAT;
          press(ARROWS[next]);
        }
        for (const [index, action] of Object.entries(BUTTONS)) {
          const button = Number(index);
          const pressed = pad.buttons[button]?.pressed ?? false;
          if (pressed && !down.has(button)) action();
          if (pressed) down.add(button);
          else down.delete(button);
        }
      }
      frame = requestAnimationFrame(poll);
    };
    const start = () => {
      if (frame === 0) frame = requestAnimationFrame(poll);
    };
    start();
    window.addEventListener("gamepadconnected", start);
    return () => {
      window.removeEventListener("gamepadconnected", start);
      cancelAnimationFrame(frame);
    };
  }, []);
}
