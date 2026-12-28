import { getCurrentWindow, LogicalPosition, LogicalSize } from "@tauri-apps/api/window";
import { playerState } from "./player.svelte";
import { notifyError } from "./toast.svelte";

const FULL_MIN_WIDTH = 1024;
const FULL_MIN_HEIGHT = 680;
const MINI_WIDTH = 440;
const MINI_HEIGHT = 160;

type SavedWindow = {
  width: number;
  height: number;
  x: number;
  y: number;
  maximized: boolean;
};

let saved: SavedWindow | null = null;
let transitioning = false;

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const nextFrame = () =>
  new Promise<void>((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
  );

export async function enterMiniMode() {
  if (playerState.miniMode || transitioning) return;
  transitioning = true;
  try {
    const win = getCurrentWindow();
    const maximized = await win.isMaximized().catch(() => false);
    if (maximized) {
      await win.unmaximize().catch(() => {});
      await sleep(150);
    }
    const scale = await win.scaleFactor();
    const inner = await win.innerSize();
    const position = await win.outerPosition();
    saved = {
      width: inner.width / scale,
      height: inner.height / scale,
      x: position.x / scale,
      y: position.y / scale,
      maximized,
    };
    playerState.miniTransition = true;
    playerState.queueOpen = false;
    playerState.showLyrics = false;
    playerState.theaterLyrics = false;
    playerState.miniMode = true;
    await nextFrame();
    await win.setMinSize(new LogicalSize(MINI_WIDTH, MINI_HEIGHT));
    await win.setDecorations(false);
    await win.setSize(new LogicalSize(MINI_WIDTH, MINI_HEIGHT));
    await win.setAlwaysOnTop(true);
    await win.setFocus().catch(() => {});
    await nextFrame();
  } catch (e) {
    playerState.miniMode = false;
    notifyError("Couldn't enter mini player", e);
  } finally {
    playerState.miniTransition = false;
    transitioning = false;
  }
}

export async function exitMiniMode() {
  if (!playerState.miniMode || transitioning) return;
  transitioning = true;
  try {
    const win = getCurrentWindow();
    playerState.miniTransition = true;
    await nextFrame();
    await win.setDecorations(true).catch(() => {});
    await win.setAlwaysOnTop(false).catch(() => {});
    await win.setMinSize(new LogicalSize(FULL_MIN_WIDTH, FULL_MIN_HEIGHT)).catch(() => {});
    if (saved) {
      const s = saved;
      saved = null;
      await win.setSize(new LogicalSize(s.width, s.height)).catch(() => {});
      await win.setPosition(new LogicalPosition(s.x, s.y)).catch(() => {});
      if (s.maximized) {
        await win.maximize().catch(() => {});
      }
    } else {
      await win.setSize(new LogicalSize(1280, 800)).catch(() => {});
    }
    await nextFrame();
    playerState.miniMode = false;
  } catch (e) {
    playerState.miniMode = false;
    notifyError("Couldn't exit mini player", e);
  } finally {
    playerState.miniTransition = false;
    transitioning = false;
  }
}

export async function toggleMiniMode() {
  if (playerState.miniMode) await exitMiniMode();
  else await enterMiniMode();
}
