import { Maximize2 } from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { Dialog } from "@/components/Dialog";
import { Button, IconButton } from "@/components/ui";
import { api } from "@/services/api";
import { episodeCode } from "@/services/format";
import { artwork } from "@/services/media";
import { useApp } from "@/stores/app";
import type { PlaybackState, PlayMode } from "@/types";
import { ProgressBar, useProgress } from "./ProgressNotice";
import { StopButton, Timeline, Tracks, Transport, Volume } from "./playerControls";
import { VideoView } from "./VideoView";

/** Con `runPlugin` el addon puede dar un vídeo o hacer cualquier otra cosa. */
const WAITING: Record<PlayMode, string> = {
  open: "El addon está buscando el vídeo.",
  runPlugin: "Esperando al addon.",
  none: "",
};

export function Player() {
  const playback = useApp((state) => state.playback);
  const videoOpen = useApp((state) => state.videoOpen);
  if (playback.status === "idle") return null;
  if (playback.status === "preparing") return <Preparing playback={playback} />;
  return videoOpen ? <VideoView playback={playback} /> : <Bar playback={playback} />;
}

function Preparing({ playback }: { playback: PlaybackState }) {
  const progress = useProgress();
  const subject = playback.context ?? playback.item;
  const backdrop = subject?.backdrop ?? null;
  const cancel = () => void api.cancelPlayback().catch(() => undefined);
  return (
    <Dialog label="Preparando la reproducción" onClose={cancel}>
      <div className="relative flex size-full items-center justify-center bg-night">
        {backdrop && (
          <Artwork source={backdrop} eager className="absolute inset-0 bg-night opacity-25" />
        )}
        <div className="relative w-full max-w-[34rem] px-8 text-center">
          <h2 className="text-3xl font-semibold tracking-[-0.03em] text-balance">
            {playback.title}
          </h2>
          <ProgressBar
            percent={progress?.percent ?? 0}
            className="mx-auto mt-8 h-1 w-56 rounded-full bg-raised"
          />
          <p className="mt-6 min-h-13 leading-relaxed text-pretty whitespace-pre-line text-ink/75">
            {progress?.text || progress?.title || WAITING[playback.item?.playMode ?? "open"]}
          </p>
          <Button nav="preparing:cancel" className="mt-6" onClick={cancel}>
            Cancelar
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

/** El vídeo sigue mientras se navega. */
function Bar({ playback }: { playback: PlaybackState }) {
  const setVideoOpen = useApp((state) => state.setVideoOpen);
  const subject = playback.context ?? playback.item;
  const detail = subject
    ? [subject.showTitle, episodeCode(subject)].filter(Boolean).join(", ")
    : "";
  return (
    <section
      aria-label="Reproducción"
      data-zone="player"
      className="relative z-10 flex items-center gap-6 border-t border-line bg-panel px-5 py-3"
    >
      <button
        type="button"
        data-nav="player:open"
        aria-label="Volver al vídeo"
        title="Volver al vídeo"
        onClick={() => setVideoOpen(true)}
        className="flex w-[24%] min-w-0 items-center gap-3.5 rounded-control text-left"
      >
        {subject && (
          <Artwork source={artwork(subject)} className="aspect-2/3 h-13 shrink-0 rounded-[0.25rem]" />
        )}
        <span className="min-w-0">
          <span className="block truncate text-[0.92rem] font-medium">{playback.title}</span>
          {detail && <span className="block truncate text-[0.8rem] text-muted">{detail}</span>}
        </span>
      </button>
      <Transport playback={playback} />
      <Timeline playback={playback} />
      <div className="flex shrink-0 items-center gap-1">
        <Tracks playback={playback} />
        <Volume playback={playback} />
        <IconButton
          label="Volver al vídeo"
          nav="player:show"
          icon={Maximize2}
          onClick={() => setVideoOpen(true)}
        />
        <StopButton />
      </div>
    </section>
  );
}
