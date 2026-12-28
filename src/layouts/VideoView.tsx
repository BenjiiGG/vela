import { ChevronDown, LoaderCircle, Maximize } from "lucide-react";
import { type MouseEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Dialog } from "@/components/Dialog";
import { IconButton } from "@/components/ui";
import { backend } from "@/services/backend";
import { focusById, topTrap } from "@/services/focus";
import { episodeCode } from "@/services/format";
import { usePlayer } from "@/services/queries";
import { useApp } from "@/stores/app";
import type { PlaybackState } from "@/types";
import { JUMP, POSITION, StopButton, Timeline, Tracks, Transport, Volume } from "./playerControls";

const HIDE_AFTER = 3000;

/** Los controles se retiran solos mientras el vídeo avanza. */
function useControls(playing: boolean) {
  const [visible, setVisible] = useState(true);
  const timer = useRef(0);
  const hideLater = useCallback(() => {
    clearTimeout(timer.current);
    if (playing) timer.current = window.setTimeout(() => setVisible(false), HIDE_AFTER);
  }, [playing]);
  const show = useCallback(() => {
    setVisible(true);
    hideLater();
  }, [hideLater]);
  useEffect(() => {
    hideLater();
    return () => clearTimeout(timer.current);
  }, [hideLater]);
  return { visible: visible || !playing, show };
}

/**
 * El vídeo se dibuja por debajo de la interfaz: aquí solo hay controles sobre
 * un fondo transparente.
 */
export function VideoView({ playback }: { playback: PlaybackState }) {
  const { mutate: send } = usePlayer();
  const setVideoOpen = useApp((state) => state.setVideoOpen);
  const playing = playback.status === "playing";
  const { visible, show } = useControls(playing);
  const view = useRef<HTMLDivElement>(null);
  const minimise = () => setVideoOpen(false);

  useLayoutEffect(() => {
    const { dataset } = document.documentElement;
    dataset.video = "open";
    return () => {
      delete dataset.video;
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      const { key } = event;
      // Con un panel o una pregunta encima, las teclas son suyas.
      if (event.ctrlKey || event.altKey || event.metaKey) return;
      if (topTrap()?.contains(view.current) !== true) return;
      show();
      if (key.toLowerCase() === "m") {
        event.preventDefault();
        send({ type: "toggleMute" });
        return;
      }
      if (visible) return;
      const jump = { ArrowLeft: -JUMP, ArrowRight: JUMP }[key];
      if (jump !== undefined && playback.canSeek) send({ type: "seekBy", value: jump });
      if (jump !== undefined || ["ArrowUp", "ArrowDown", "Enter"].includes(key)) {
        event.preventDefault();
        event.stopPropagation();
        focusById(POSITION);
      }
    };
    window.addEventListener("keydown", onKeyDown, { capture: true });
    return () => window.removeEventListener("keydown", onKeyDown, { capture: true });
  }, [visible, show, send, playback.canSeek]);

  const onVideo = (event: MouseEvent) => event.target === event.currentTarget;
  const subject = playback.context ?? playback.item;
  const detail = subject
    ? [subject.showTitle, episodeCode(subject)].filter(Boolean).join(", ")
    : "";
  const shade = `absolute inset-x-0 px-8 transition-opacity duration-200 ${visible ? "opacity-100" : "pointer-events-none opacity-0"}`;
  return (
    <Dialog label="Vídeo" onClose={minimise}>
      <div
        ref={view}
        className={`relative size-full ${visible ? "" : "cursor-none"}`}
        onMouseMove={show}
        onClick={(event) => onVideo(event) && send({ type: "togglePause" })}
        onDoubleClick={(event) => onVideo(event) && void backend.toggleFullscreen()}
      >
        {playback.buffering && (
          <div
            role="status"
            aria-label="Cargando el vídeo"
            className="pointer-events-none absolute inset-0 grid place-items-center"
          >
            <LoaderCircle className="size-12 animate-spin text-ink" strokeWidth={1.6} aria-hidden />
          </div>
        )}
        <div className={`${shade} top-0 bg-linear-to-b from-night/80 to-transparent pt-5 pb-16`}>
          <div className="flex items-center gap-4">
            <IconButton
              label="Seguir navegando"
              nav="video:minimise"
              icon={ChevronDown}
              onClick={minimise}
            />
            <div className="min-w-0">
              <p className="truncate text-lg leading-tight font-semibold tracking-tight">
                {playback.title}
              </p>
              {detail && <p className="mt-0.5 truncate text-[0.88rem] text-ink/75">{detail}</p>}
            </div>
          </div>
        </div>
        <div className={`${shade} bottom-0 bg-linear-to-t from-night/90 to-transparent pt-24 pb-6`}>
          <Timeline playback={playback} start />
          <div className="mt-3 flex items-center gap-4">
            <Transport playback={playback} />
            <div className="ml-auto flex items-center gap-2">
              <Tracks playback={playback} />
              <Volume playback={playback} />
              <IconButton
                label="Pantalla completa"
                nav="video:fullscreen"
                icon={Maximize}
                onClick={() => void backend.toggleFullscreen()}
              />
              <StopButton />
            </div>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
