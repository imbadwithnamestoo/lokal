import { invoke } from "@tauri-apps/api/core";
import { notifyError } from "./toast.svelte";
import { startListening } from "./history.svelte";
import type { Track } from "./types";

export const playerState = $state({
  selected: null as Track | null,
  queue: [] as Track[],
  originalQueue: [] as Track[],
  queueIndex: -1,
  playing: false,
  shuffle: false,
  repeat: "off" as "off" | "all" | "one",
  queueOpen: false,
  showLyrics: false,
  theaterLyrics: false,
  miniMode: false,
  miniTransition: false,
  restorePath: null as string | null,
  restorePosition: null as number | null,
});

let lastKnownPosition = 0;

export function setPlaybackPosition(secs: number) {
  lastKnownPosition = Number.isFinite(secs) ? Math.max(0, secs) : 0;
}

export function getPlaybackPosition() {
  return lastKnownPosition;
}

function shuffleArray<T>(arr: T[]): T[] {
  const copy = [...arr];
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy;
}

function setQueue(list: Track[], currentTrack: Track) {
  playerState.originalQueue = [...list];
  if (playerState.shuffle) {
    const rest = list.filter((t) => t.id !== currentTrack.id);
    playerState.queue = [currentTrack, ...shuffleArray(rest)];
    playerState.queueIndex = 0;
  } else {
    playerState.queue = [...list];
    playerState.queueIndex = playerState.queue.findIndex((t) => t.id === currentTrack.id);
  }
}

export async function toggleShuffle() {
  playerState.shuffle = !playerState.shuffle;
  await invoke("discard_preload").catch(() => {});
  const sel = playerState.selected;
  if (!sel) return;
  const base =
    playerState.originalQueue.length > 1 ? playerState.originalQueue : playerState.queue;
  if (playerState.shuffle) {
    const rest = base.filter((t) => t.id !== sel.id);
    playerState.queue = [sel, ...shuffleArray(rest)];
    playerState.queueIndex = 0;
  } else {
    playerState.queue = [...base];
    playerState.queueIndex = playerState.queue.findIndex((t) => t.id === sel.id);
    if (playerState.queueIndex < 0) playerState.queueIndex = 0;
  }
}

export async function playSingle(track: Track) {
  playerState.selected = track;
  playerState.queue = [track];
  playerState.originalQueue = [track];
  playerState.queueIndex = 0;
  try {
    await invoke("play_track", { path: track.path });
    playerState.playing = true;
    startListening(track.id);
  } catch (e) {
    console.error("Playback failed:", e);
    notifyError(`Couldn't play "${track.title}"`, e);
    playerState.playing = false;
  }
}

export async function selectTrack(track: Track, sourceList: Track[]) {
  playerState.selected = track;
  setQueue(sourceList, track);
  try {
    await invoke("play_track", { path: track.path });
    playerState.playing = true;
    startListening(track.id);
  } catch (e) {
    console.error("Playback failed:", e);
    notifyError(`Couldn't play "${track.title}"`, e);
    playerState.playing = false;
  }
}

export async function playAlbum(albumTracks: Track[]) {
  if (albumTracks.length === 0) return;
  playerState.shuffle = false;
  playerState.queue = [...albumTracks];
  playerState.originalQueue = [...albumTracks];
  playerState.queueIndex = 0;
  playerState.selected = playerState.queue[0];
  try {
    await invoke("play_track", { path: playerState.queue[0].path });
    playerState.playing = true;
    startListening(playerState.queue[0].id);
  } catch (e) {
    console.error("Playback failed:", e);
    notifyError(`Couldn't play "${playerState.queue[0].title}"`, e);
    playerState.playing = false;
  }
}

export async function shuffleAlbum(albumTracks: Track[]) {
  if (albumTracks.length === 0) return;
  const shuffled = shuffleArray(albumTracks);
  playerState.shuffle = true;
  playerState.queue = [...shuffled];
  playerState.originalQueue = [...albumTracks];
  playerState.queueIndex = 0;
  playerState.selected = playerState.queue[0];
  try {
    await invoke("play_track", { path: playerState.queue[0].path });
    playerState.playing = true;
    startListening(playerState.queue[0].id);
  } catch (e) {
    console.error("Playback failed:", e);
    notifyError(`Couldn't play "${playerState.queue[0].title}"`, e);
    playerState.playing = false;
  }
}

export function playNextQueueItem() {
  if (playerState.queue.length === 0) {
    playerState.playing = false;
    return;
  }
  if (playerState.queueIndex < playerState.queue.length - 1) {
    playQueueIndex(playerState.queueIndex + 1);
  } else if (playerState.repeat === "all") {
    playQueueIndex(0);
  } else {
    playerState.playing = false;
    invoke("stop_audio").catch(() => {});
  }
}

export function playPrevQueueItem() {
  if (playerState.queueIndex > 0) {
    playQueueIndex(playerState.queueIndex - 1);
  } else if (playerState.repeat === "all" && playerState.queue.length > 0) {
    playQueueIndex(playerState.queue.length - 1);
  }
}

export function playQueueIndex(index: number) {
  if (index < 0 || index >= playerState.queue.length) return;
  const track = playerState.queue[index];
  playerState.queueIndex = index;
  playerState.selected = track;
  invoke("play_track", { path: track.path })
    .then(() => {
      playerState.playing = true;
      startListening(track.id);
    })
    .catch((e) => {
      notifyError(`Couldn't play "${track.title}"`, e);
      playerState.playing = false;
    });
}

export function advanceGaplessTo(track: Track) {
  const idx = playerState.queue.findIndex((t) => t.id === track.id);
  if (idx >= 0) playerState.queueIndex = idx;
  playerState.selected = track;
  startListening(track.id);
}

export async function advanceAndPlay(track: Track) {
  const idx = playerState.queue.findIndex((t) => t.id === track.id);
  if (idx >= 0) playerState.queueIndex = idx;
  playerState.selected = track;
  try {
    await invoke("play_track", { path: track.path });
    playerState.playing = true;
    startListening(track.id);
  } catch (e) {
    console.error("Playback failed:", e);
    notifyError(`Couldn't play "${track.title}"`, e);
    playerState.playing = false;
  }
}

export function insertPlayNext(track: Track) {
  const insertAt =
    playerState.queueIndex >= 0 ? playerState.queueIndex + 1 : playerState.queue.length;
  const next = [...playerState.queue];
  next.splice(insertAt, 0, track);
  playerState.queue = next;
  playerState.originalQueue = [...playerState.originalQueue, track];
}

export function appendToQueue(track: Track) {
  playerState.queue = [...playerState.queue, track];
  playerState.originalQueue = [...playerState.originalQueue, track];
}

export function appendManyToQueue(tracks: Track[]) {
  playerState.queue = [...playerState.queue, ...tracks];
  playerState.originalQueue = [...playerState.originalQueue, ...tracks];
}

export function removeFromQueue(index: number) {
  if (index <= playerState.queueIndex) return;
  const removed = playerState.queue[index];
  playerState.queue = playerState.queue.filter((_, i) => i !== index);
  playerState.originalQueue = playerState.originalQueue.filter((t) => t.id !== removed.id);
}

export function reorderQueue(fromIndex: number, toIndex: number) {
  const q = playerState.queue;
  const min = playerState.queueIndex + 1;
  if (fromIndex < min || fromIndex >= q.length) return;
  const clampedTo = Math.max(min, Math.min(toIndex, q.length - 1));
  if (clampedTo === fromIndex) return;
  const next = [...q];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(clampedTo, 0, moved);
  playerState.queue = next;
}

export function clearQueue() {
  if (playerState.selected) {
    playerState.queue = [playerState.selected];
    playerState.originalQueue = [playerState.selected];
    playerState.queueIndex = 0;
  } else {
    playerState.queue = [];
    playerState.originalQueue = [];
    playerState.queueIndex = -1;
  }
}

export async function togglePlay() {
  if (!playerState.selected) return;
  try {
    const paused = await invoke<boolean>("toggle_pause");
    playerState.playing = !paused;
  } catch (e) {
    notifyError("Playback control failed", e);
  }
}

let seekPendingUntil = 0;
let pendingSeekTarget: number | null = null;

export function markSeekPending(ms = 400) {
  seekPendingUntil = Date.now() + ms;
}

export function clearSeekPending() {
  seekPendingUntil = 0;
  pendingSeekTarget = null;
}

export function isSeekPending() {
  return Date.now() < seekPendingUntil;
}

export async function seekRelative(delta: number) {
  const sel = playerState.selected;
  if (!sel) return;
  try {
    const base =
      pendingSeekTarget !== null && isSeekPending()
        ? pendingSeekTarget
        : await invoke<number>("get_position");
    const target = Math.max(0, Math.min(sel.duration_secs, Math.floor(base + delta)));
    pendingSeekTarget = target;
    markSeekPending();
    if (typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("lokalmusic:seek", { detail: target }));
    }
    await invoke("seek_audio", { secs: target });
  } catch (e) {
    notifyError("Seeking failed", e);
  }
}