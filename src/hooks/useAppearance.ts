import { useLayoutEffect } from "react";
import type { Settings } from "@/types";

/** Texto negro o blanco, el que más contraste con el acento. */
export function readableOn(hex: string): string {
  const channel = (start: number) => {
    const value = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return luminance > 0.18 ? "#090a0c" : "#f5f5f7";
}

export function useAppearance(appearance: Settings["appearance"] | undefined): void {
  useLayoutEffect(() => {
    if (!appearance) return;
    const { style, dataset } = document.documentElement;
    const scale = (appearance.scale / 100) * (appearance.tvMode ? 1.3 : 1);
    style.setProperty("--accent", appearance.accent);
    style.setProperty("--on-accent", readableOn(appearance.accent));
    style.setProperty("--ui-scale", String(scale));
    dataset.card = appearance.cardSize;
    dataset.motion = appearance.reduceMotion ? "reduced" : "full";
  }, [appearance]);
}
