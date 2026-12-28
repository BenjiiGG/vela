import { create } from "zustand";
import type { AddonDialog, AddonProgress, PlaybackState } from "@/types";

export interface Toast {
  id: number;
  tone: "info" | "error";
  message: string;
}

export const IDLE: PlaybackState = {
  status: "idle",
  item: null,
  context: null,
  title: null,
  position: 0,
  duration: 0,
  canSeek: false,
  buffering: false,
  volume: 100,
  muted: false,
  audioTracks: [],
  audioTrack: null,
  subtitles: [],
  subtitle: null,
  error: null,
};

interface AppState {
  playback: PlaybackState;
  /** El vídeo ocupa la ventana. Si no, sigue sonando en la barra inferior. */
  videoOpen: boolean;
  /** Preguntas de addons, por orden de llegada. */
  dialogs: AddonDialog[];
  progress: AddonProgress[];
  toasts: Toast[];
  searchText: string;
  setPlayback: (playback: PlaybackState) => void;
  setVideoOpen: (open: boolean) => void;
  addDialog: (dialog: AddonDialog) => void;
  removeDialog: (id: number) => void;
  setProgress: (progress: AddonProgress) => void;
  removeProgress: (id: number) => void;
  setSearchText: (text: string) => void;
  notify: (message: string, tone?: Toast["tone"]) => void;
  dismiss: (id: number) => void;
}

let nextToast = 1;

export const useApp = create<AppState>()((set, get) => ({
  playback: IDLE,
  videoOpen: false,
  dialogs: [],
  progress: [],
  toasts: [],
  searchText: "",
  setPlayback: (playback) => set({ playback }),
  setVideoOpen: (videoOpen) => set({ videoOpen }),
  addDialog: (dialog) =>
    set(({ dialogs }) => ({
      dialogs: [...dialogs.filter((other) => other.id !== dialog.id), dialog],
    })),
  removeDialog: (id) =>
    set(({ dialogs }) => ({ dialogs: dialogs.filter((dialog) => dialog.id !== id) })),
  setProgress: (progress) =>
    set((state) => ({
      progress: [...state.progress.filter((other) => other.id !== progress.id), progress],
    })),
  removeProgress: (id) =>
    set((state) => ({ progress: state.progress.filter((other) => other.id !== id) })),
  setSearchText: (searchText) => set({ searchText }),
  notify: (message, tone = "info") => {
    const id = nextToast++;
    set(({ toasts }) => ({
      toasts: [...toasts.filter((toast) => toast.message !== message).slice(-2), { id, tone, message }],
    }));
    setTimeout(() => get().dismiss(id), tone === "error" ? 7000 : 3500);
  },
  dismiss: (id) => set(({ toasts }) => ({ toasts: toasts.filter((toast) => toast.id !== id) })),
}));
