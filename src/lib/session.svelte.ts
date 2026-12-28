import { invoke } from "@tauri-apps/api/core";
import {
  getPlaybackPosition,
  playerState,
  setPlaybackPosition,
} from "./player.svelte";
import type { Track } from "./types";

export interface StoredPlaybackSession {
  queue_ids: string[];
  original_queue_ids: string[];
  selected_id: string | null;
  queue_index: number;
  shuffle: boolean;
  repeat: "off" | "all" | "one";
  position_secs: number;
}

let saveChain: Promise<void> = Promise.resolve();

export function persistPlaybackSession() {
  const session: StoredPlaybackSession = {
    queue_ids: playerState.queue.map((t) => t.id),
    original_queue_ids: playerState.originalQueue.map((t) => t.id),
    selected_id: playerState.selected?.id ?? null,
    queue_index: playerState.queueIndex,
    shuffle: playerState.shuffle,
    repeat: playerState.repeat,
    position_secs: getPlaybackPosition(),
  };
  saveChain = saveChain
    .then(async () => {
      await invoke("save_session", { session });
    })
    .catch((e) => {
      console.error("Failed to save playback session:", e);
    });
  return saveChain;
}

export async function restorePlaybackSession(tracks: Track[]) {
  let saved: StoredPlaybackSession | null = null;
  try {
    saved = await invoke<StoredPlaybackSession | null>("load_session");
  } catch (e) {
    console.error("Failed to load playback session:", e);
    return;
  }
  if (!saved) return;

  const repeat =
    saved.repeat === "all" || saved.repeat === "one" ? saved.repeat : "off";
  playerState.shuffle = Boolean(saved.shuffle);
  playerState.repeat = repeat;

  const byId = new Map(tracks.map((t) => [t.id, t]));
  const savedQueueIds = Array.isArray(saved.queue_ids) ? saved.queue_ids : [];
  const queueEntries = savedQueueIds
    .map((id, index) => ({ track: byId.get(id), index }))
    .filter((e): e is { track: Track; index: number } => Boolean(e.track));
  let queue = queueEntries.map((e) => e.track);

  let savedIndex = Number.isFinite(saved.queue_index)
    ? Math.trunc(saved.queue_index)
    : -1;
  let queueIndex = queueEntries.findIndex((e) => e.index === savedIndex);
  if (queueIndex < 0 && queue.length > 0) {
    queueIndex = Math.min(Math.max(savedIndex, 0), queue.length - 1);
  }

  let selected = saved.selected_id ? byId.get(saved.selected_id) ?? null : null;
  if (selected && queue.length > 0) {
    const idx = queue.findIndex((t) => t.id === selected!.id);
    if (idx >= 0) {
      queueIndex = idx;
    } else {
      selected = queue[Math.max(0, queueIndex)] ?? null;
    }
  } else if (!selected && queue.length > 0) {
    selected = queue[Math.max(0, queueIndex)] ?? null;
  } else if (selected && queue.length === 0) {
    queue = [selected];
    queueIndex = 0;
  }

  if (!selected) {
    queue = [];
    queueIndex = -1;
  }

  const savedOriginal = Array.isArray(saved.original_queue_ids)
    ? saved.original_queue_ids
    : [];
  let originalQueue = savedOriginal
    .map((id) => byId.get(id))
    .filter((t): t is Track => Boolean(t));
  if (originalQueue.length === 0) {
    originalQueue = [...queue];
  }

  let position = Number.isFinite(saved.position_secs)
    ? Math.max(0, saved.position_secs)
    : 0;
  if (selected && selected.duration_secs > 0) {
    if (position >= selected.duration_secs - 1) position = 0;
    position = Math.min(position, selected.duration_secs);
  }

  if (selected) {
    try {
      await invoke("prepare_track", { path: selected.path, secs: position });
    } catch (e) {
      console.warn("Could not restore previous track:", e);
      selected = null;
      queue = [];
      originalQueue = [];
      queueIndex = -1;
      position = 0;
    }
  }

  playerState.queue = queue;
  playerState.originalQueue = originalQueue;
  playerState.queueIndex = queueIndex;
  playerState.selected = selected;
  playerState.playing = false;
  playerState.restorePath = selected ? selected.path : null;
  playerState.restorePosition = selected ? position : null;
  setPlaybackPosition(position);
}
