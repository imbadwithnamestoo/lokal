import { invoke } from "@tauri-apps/api/core";
import type { PlayStats } from "./types";

export const historyState = $state({
  tracks: {} as Record<string, PlayStats>,
});

let saveChain: Promise<void> = Promise.resolve();
let saveTimer: ReturnType<typeof setTimeout> | null = null;

function flushSave() {
  const snapshot = JSON.parse(JSON.stringify(historyState.tracks)) as Record<
    string,
    PlayStats
  >;
  saveChain = saveChain
    .then(() =>
      invoke<void>("save_history_command", { history: { tracks: snapshot } })
    )
    .catch((e) => {
      console.error("Failed to save play history:", e);
    });
  return saveChain;
}

function scheduleSave() {
  if (saveTimer !== null) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    void flushSave();
  }, 400);
}

export async function loadHistory() {
  try {
    const loaded = await invoke<{ tracks: Record<string, PlayStats> } | null>(
      "load_history_command"
    );
    historyState.tracks = loaded?.tracks ?? {};
  } catch (e) {
    console.error("Failed to load play history:", e);
  }
}

function recordPlay(trackId: string) {
  const previous = historyState.tracks[trackId];
  historyState.tracks = {
    ...historyState.tracks,
    [trackId]: {
      play_count: (previous?.play_count ?? 0) + 1,
      last_played_secs: Math.floor(Date.now() / 1000),
    },
  };
  scheduleSave();
}

let listeningTrackId: string | null = null;
let listenedSecs = 0;
let listenCounted = false;

/** How long a track must be listened to before a play is counted. */
export function listenThresholdSecs(durationSecs: number): number {
  if (!Number.isFinite(durationSecs) || durationSecs <= 0) return 30;
  return Math.min(durationSecs / 2, 240);
}

/**
 * Resets the listen tracker for a new playback session. Called when a track
 * starts playing (including restarts of the same track), but a play is only
 * recorded once the listener has actually heard enough of it.
 */
export function startListening(trackId: string) {
  listeningTrackId = trackId;
  listenedSecs = 0;
  listenCounted = false;
}

/** Feeds elapsed listening time into the current track's play counter. */
export function tickListening(
  track: { id: string; duration_secs: number },
  elapsedSecs = 1
) {
  if (listeningTrackId !== track.id) startListening(track.id);
  if (listenCounted) return;
  listenedSecs += elapsedSecs;
  if (listenedSecs >= listenThresholdSecs(track.duration_secs)) {
    listenCounted = true;
    recordPlay(track.id);
  }
}

export function playStatsFor(trackId: string): PlayStats | undefined {
  return historyState.tracks[trackId];
}

export function flushHistory() {
  if (saveTimer !== null) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  return flushSave();
}

export function formatLastPlayed(secs: number | null | undefined): string {
  if (!secs) return "—";
  const date = new Date(secs * 1000);
  if (Number.isNaN(date.getTime())) return "—";
  const now = new Date();
  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();
  if (sameDay) {
    return date.toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  }
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const isYesterday =
    date.getFullYear() === yesterday.getFullYear() &&
    date.getMonth() === yesterday.getMonth() &&
    date.getDate() === yesterday.getDate();
  if (isYesterday) return "Yesterday";
  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: sameYear ? undefined : "numeric",
  });
}
