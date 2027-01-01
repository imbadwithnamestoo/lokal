import { invoke } from "@tauri-apps/api/core";
import { notify, notifyError } from "./toast.svelte";
import { playerState, setPlaybackPosition } from "./player.svelte";

export const SLEEP_FADE_OPTIONS = [0, 5, 10, 15, 20, 30] as const;
const FADE_STORAGE_KEY = "lokalmusic_sleep_fade_secs";

function initialFadeSecs(): number {
  try {
    if (typeof localStorage === "undefined") return 10;
    const saved = Number(localStorage.getItem(FADE_STORAGE_KEY));
    if ((SLEEP_FADE_OPTIONS as readonly number[]).includes(saved)) return saved;
  } catch {}
  return 10;
}

export const sleepTimerState = $state({
  active: false,
  fading: false,
  endsAt: null as number | null,
  remainingMs: 0,
  totalMs: 0,
  fadeSecs: initialFadeSecs(),
});

let intervalId: ReturnType<typeof setInterval> | null = null;
let runId = 0;

function clearTicker() {
  if (intervalId !== null) {
    clearInterval(intervalId);
    intervalId = null;
  }
}

function resetState() {
  sleepTimerState.active = false;
  sleepTimerState.fading = false;
  sleepTimerState.endsAt = null;
  sleepTimerState.remainingMs = 0;
  sleepTimerState.totalMs = 0;
}

function tick(id: number) {
  if (id !== runId || !sleepTimerState.active || sleepTimerState.endsAt === null) return;
  const remaining = Math.max(0, sleepTimerState.endsAt - Date.now());
  sleepTimerState.remainingMs = remaining;
  if (!sleepTimerState.fading && remaining <= sleepTimerState.fadeSecs * 1000) {
    void beginFade(id);
  }
}

function scheduleTicker(id: number) {
  clearTicker();
  tick(id);
  intervalId = setInterval(() => tick(id), 200);
}

export function formatSleepRemaining(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function shouldHoldPlaybackForSleepTimer(): boolean {
  if (!sleepTimerState.active) return false;
  if (sleepTimerState.fading) return true;
  if (sleepTimerState.endsAt === null) return false;
  return sleepTimerState.endsAt - Date.now() <= sleepTimerState.fadeSecs * 1000;
}

export function setSleepFadeSecs(secs: number) {
  if (!Number.isFinite(secs) || sleepTimerState.fading) return;
  const clamped = Math.min(60, Math.max(0, Math.round(secs)));
  sleepTimerState.fadeSecs = clamped;
  try {
    localStorage.setItem(FADE_STORAGE_KEY, String(clamped));
  } catch {}
}

export function startSleepTimer(minutes: number) {
  if (!Number.isFinite(minutes) || minutes <= 0) return;
  runId += 1;
  const id = runId;
  const totalMs = Math.round(minutes * 60_000);
  if (totalMs <= 0) return;

  // Cancel any in-progress fade from a previous timer before starting anew.
  invoke("cancel_sleep_fade").catch(() => {});

  sleepTimerState.active = true;
  sleepTimerState.fading = false;
  sleepTimerState.endsAt = Date.now() + totalMs;
  sleepTimerState.totalMs = totalMs;
  sleepTimerState.remainingMs = totalMs;
  scheduleTicker(id);
  notify(`Sleep timer set for ${formatSleepRemaining(totalMs)}`, "success");
}

export function cancelSleepTimer(announce = true) {
  const wasFading = sleepTimerState.fading;
  runId += 1;
  clearTicker();
  resetState();
  if (wasFading) {
    invoke("cancel_sleep_fade").catch(() => {});
  }
  if (announce) {
    notify(wasFading ? "Fade-out canceled" : "Sleep timer canceled", "info");
  }
}

async function beginFade(id: number) {
  if (id !== runId || sleepTimerState.fading) return;
  sleepTimerState.fading = true;
  const endsAt = sleepTimerState.endsAt ?? Date.now();
  const secs = Math.max(0, (endsAt - Date.now()) / 1000);
  try {
    await invoke("sleep_fade_out", { secs });
  } catch (e) {
    console.error("Sleep fade failed:", e);
    notifyError("Sleep timer failed", e);
    await invoke("stop_audio").catch(() => {});
  } finally {
    if (id === runId) {
      clearTicker();
      resetState();
      playerState.playing = false;
      setPlaybackPosition(0);
      if (typeof window !== "undefined") {
        window.dispatchEvent(new Event("lokalmusic:sleep-ended"));
      }
    }
  }
}
