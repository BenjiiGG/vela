import {
  Captions,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  Square,
  Volume2,
  VolumeX,
} from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { Dialog } from "@/components/Dialog";
import { IconButton } from "@/components/ui";
import { clock } from "@/services/format";
import { usePlayer } from "@/services/queries";
import type { PlaybackState, Track } from "@/types";

export const JUMP = 10;
export const POSITION = "player:position";
/** Con el teclado o el mando se salta al dejar de pulsar. */
const SETTLE = 400;

/** Barra deslizante que también obedece a flechas y mando. */
function Slider({
  label,
  nav,
  value,
  max,
  step,
  disabled = false,
  start = false,
  className,
  onChange,
  onRelease,
  onGrab,
}: {
  label: string;
  nav: string;
  value: number;
  max: number;
  step: number;
  disabled?: boolean;
  start?: boolean;
  className: string;
  onChange: (value: number) => void;
  onRelease?: () => void;
  onGrab?: () => void;
}) {
  const onKeyDown = (event: KeyboardEvent) => {
    const sign = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (sign === undefined || disabled) return;
    event.preventDefault();
    onChange(Math.max(0, Math.min(max, value + sign * step)));
  };
  return (
    <input
      type="range"
      aria-label={label}
      data-nav={nav}
      {...(start && { "data-nav-start": "" })}
      min={0}
      max={max}
      step={1}
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(event.target.valueAsNumber)}
      onKeyDown={onKeyDown}
      onPointerDown={onGrab}
      onPointerUp={onRelease}
      onBlur={onRelease}
      className={className}
      style={{ "--fill": `${max > 0 ? (value / max) * 100 : 0}%` }}
    />
  );
}

export function Timeline({ playback, start }: { playback: PlaybackState; start?: boolean }) {
  const { mutate: send } = usePlayer();
  // Mientras se mueve manda la mano, no la posición que llega del vídeo.
  const [target, setTarget] = useState<number | null>(null);
  const held = useRef(false);
  const position = Math.floor(target ?? playback.position);
  const commit = () => {
    held.current = false;
    if (target === null) return;
    send({ type: "seekTo", value: target });
    setTarget(null);
  };
  const latest = useRef(commit);
  useEffect(() => {
    latest.current = commit;
  });
  useEffect(() => {
    if (target === null || held.current) return;
    const timer = setTimeout(() => latest.current(), SETTLE);
    return () => clearTimeout(timer);
  }, [target]);
  return (
    <div className="flex min-w-0 flex-1 items-center gap-3 text-[0.8rem] tabular-nums">
      <span className="min-w-10 text-right text-ink/75">{clock(position)}</span>
      <Slider
        label="Posición"
        nav={POSITION}
        start={start ?? false}
        value={position}
        max={Math.max(1, Math.floor(playback.duration))}
        step={JUMP}
        disabled={!playback.canSeek}
        onGrab={() => {
          held.current = true;
        }}
        onChange={setTarget}
        onRelease={commit}
        className="min-w-20 flex-1"
      />
      <span className="min-w-10 text-ink/75">{clock(playback.duration)}</span>
    </div>
  );
}

export function Transport({ playback }: { playback: PlaybackState }) {
  const { mutate: send } = usePlayer();
  const paused = playback.status === "paused";
  return (
    <div className="flex shrink-0 items-center gap-2">
      <IconButton
        label={`Retroceder ${JUMP} segundos`}
        nav="player:back"
        icon={RotateCcw}
        disabled={!playback.canSeek}
        onClick={() => send({ type: "seekBy", value: -JUMP })}
      />
      <IconButton
        label={paused ? "Reproducir" : "Pausar"}
        nav="player:toggle"
        icon={paused ? Play : Pause}
        className="bg-ink text-night hover:bg-white"
        onClick={() => send({ type: "togglePause" })}
      />
      <IconButton
        label={`Avanzar ${JUMP} segundos`}
        nav="player:forward"
        icon={RotateCw}
        disabled={!playback.canSeek}
        onClick={() => send({ type: "seekBy", value: JUMP })}
      />
    </div>
  );
}

export function Volume({ playback }: { playback: PlaybackState }) {
  const { mutate: send } = usePlayer();
  return (
    <div className="flex shrink-0 items-center gap-1">
      <IconButton
        label={playback.muted ? "Activar sonido" : "Silenciar"}
        nav="player:mute"
        icon={playback.muted ? VolumeX : Volume2}
        onClick={() => send({ type: "toggleMute" })}
      />
      <Slider
        label="Volumen"
        nav="player:volume"
        value={playback.volume}
        max={100}
        step={5}
        onChange={(value) => send({ type: "setVolume", value })}
        className="hidden w-24 xl:block"
      />
    </div>
  );
}

export function StopButton() {
  const { mutate: send } = usePlayer();
  return (
    <IconButton
      label="Detener"
      nav="player:stop"
      icon={Square}
      onClick={() => send({ type: "stop" })}
    />
  );
}

/** Audio y subtítulos en un mismo panel. Solo aparece si hay algo que elegir. */
export function Tracks({ playback }: { playback: PlaybackState }) {
  const [open, setOpen] = useState(false);
  const { mutate: send } = usePlayer();
  const { audioTracks, subtitles } = playback;
  if (audioTracks.length < 2 && subtitles.length === 0) return null;
  return (
    <>
      <IconButton
        label="Audio y subtítulos"
        nav="player:tracks"
        icon={Captions}
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      />
      {open && (
        <Dialog label="Audio y subtítulos" onClose={() => setOpen(false)}>
          <div className="size-full" onClick={() => setOpen(false)}>
            <div
              className="absolute right-6 bottom-28 flex max-h-[60vh] rounded-card bg-raised p-4 shadow-[0_1rem_3rem_rgb(0_0_0/0.6)]"
              onClick={(event) => event.stopPropagation()}
            >
              {audioTracks.length > 1 && (
                <TrackList
                  title="Audio"
                  tracks={audioTracks}
                  value={playback.audioTrack}
                  onPick={(value) => value !== null && send({ type: "setAudio", value })}
                />
              )}
              {subtitles.length > 0 && (
                <TrackList
                  title="Subtítulos"
                  tracks={subtitles}
                  none="Sin subtítulos"
                  value={playback.subtitle}
                  onPick={(value) => send({ type: "setSubtitle", value })}
                />
              )}
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}

function TrackList({
  title,
  tracks,
  none,
  value,
  onPick,
}: {
  title: string;
  tracks: readonly Track[];
  none?: string;
  value: number | null;
  onPick: (index: number | null) => void;
}) {
  const options: { index: number | null; label: string }[] = [
    ...(none ? [{ index: null, label: none }] : []),
    ...tracks,
  ];
  return (
    <div className="flex w-60 flex-col" role="radiogroup" aria-label={title}>
      <h3 className="px-3 pb-2 font-semibold tracking-tight">{title}</h3>
      <div className="min-h-0 overflow-y-auto">
        {options.map(({ index, label }) => {
          const active = index === value;
          return (
            <button
              key={index ?? "none"}
              type="button"
              role="radio"
              aria-checked={active}
              data-nav={`track:${title}:${index ?? "none"}`}
              {...(active && { "data-nav-start": "" })}
              onClick={() => onPick(index)}
              className={`flex min-h-10 w-full items-center rounded-control px-3 py-1.5 text-left text-[0.92rem] leading-snug hover:bg-raised-hover focus-visible:bg-raised-hover focus-visible:-outline-offset-3 ${active ? "font-medium text-accent" : ""}`}
            >
              {label}
            </button>
          );
        })}
      </div>
    </div>
  );
}
