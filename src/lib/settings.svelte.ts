import { invoke } from "@tauri-apps/api/core";
import { notifyError } from "./toast.svelte";

export type ThemeMode = "dark" | "light" | "system";
export type NormalizationMode = "off" | "track" | "album";

export interface Preferences {
  theme: ThemeMode;
  accent: string;
  gapless: boolean;
  output_device: string | null;
  normalization: NormalizationMode;
  crossfade: boolean;
  crossfade_secs: number;
  eq_enabled: boolean;
  eq_gains: number[];
  auto_fetch_lyrics: boolean;
  refresh_on_startup: boolean;
  watch_library: boolean;
  minimize_to_tray: boolean;
}

export const EQ_FREQS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS = [
  { id: "flat", name: "Flat", gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  { id: "bass", name: "Bass Boost", gains: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0] },
  { id: "treble", name: "Treble Boost", gains: [0, 0, 0, 0, 0, 1, 2, 4, 5, 6] },
  { id: "rock", name: "Rock", gains: [5, 4, 2, 0, -1, 0, 2, 3, 4, 4] },
  { id: "pop", name: "Pop", gains: [-1, 0, 2, 4, 4, 3, 1, 0, 0, 0] },
  { id: "jazz", name: "Jazz", gains: [4, 3, 1, 2, -1, -1, 0, 2, 3, 4] },
  { id: "classical", name: "Classical", gains: [4, 3, 2, 1, 0, -1, 0, 2, 3, 4] },
  { id: "electronic", name: "Electronic", gains: [5, 4, 1, 0, -2, 2, 0, 2, 4, 5] },
  { id: "vocal", name: "Vocal", gains: [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1] },
  { id: "loudness", name: "Loudness", gains: [6, 4, 0, 0, -2, -1, 0, 1, 4, 6] },
] as const;

export function formatEqFreq(freq: number): string {
  return freq >= 1000 ? `${freq / 1000}k` : `${freq}`;
}

export const ACCENT_PRESETS = [
  { name: "Violet", value: "#7c5cff" },
  { name: "Blue", value: "#3b82f6" },
  { name: "Cyan", value: "#06b6d4" },
  { name: "Emerald", value: "#10b981" },
  { name: "Amber", value: "#f59e0b" },
  { name: "Rose", value: "#f43f5e" },
] as const;

export const settingsState = $state({
  theme: "dark" as ThemeMode,
  accent: "#7c5cff",
  gapless: true,
  outputDevice: null as string | null,
  normalization: "off" as NormalizationMode,
  crossfade: false,
  crossfadeSecs: 4,
  eqEnabled: false,
  eqGains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] as number[],
  autoFetchLyrics: false,
  refreshOnStartup: false,
  watchLibrary: false,
  minimizeToTray: true,
  loaded: false,
});

const DEFAULT_ACCENT = "#7c5cff";
const HEX_RE = /^#[0-9a-fA-F]{6}$/;

function normalizeTheme(value: unknown): ThemeMode {
  return value === "light" || value === "system" || value === "dark" ? value : "dark";
}

function normalizeAccent(value: unknown): string {
  return typeof value === "string" && HEX_RE.test(value) ? value : DEFAULT_ACCENT;
}

function normalizeNormalization(value: unknown): NormalizationMode {
  return value === "track" || value === "album" ? value : "off";
}

function normalizeCrossfadeSecs(value: unknown): number {
  const num = Number(value);
  if (!Number.isFinite(num)) return 4;
  return Math.min(12, Math.max(1, Math.round(num)));
}

export function clampEqGain(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.min(12, Math.max(-12, Math.round(value)));
}

function normalizeEqGains(value: unknown): number[] {
  const list = Array.isArray(value) ? value : [];
  return EQ_FREQS.map((_, i) => clampEqGain(Number(list[i] ?? 0)));
}

function effectiveTheme(): "dark" | "light" {
  if (settingsState.theme === "light") return "light";
  if (settingsState.theme === "dark") return "dark";
  if (typeof window !== "undefined" && window.matchMedia("(prefers-color-scheme: light)").matches) {
    return "light";
  }
  return "dark";
}

export function applyAppearance() {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.theme = effectiveTheme();
  document.documentElement.style.setProperty("--accent", settingsState.accent);
}

function mirrorForPrePaint() {
  try {
    localStorage.setItem(
      "lokalmusic_preferences",
      JSON.stringify({ theme: settingsState.theme, accent: settingsState.accent })
    );
  } catch {}
}

let systemThemeBound = false;
function bindSystemTheme() {
  if (systemThemeBound || typeof window === "undefined") return;
  systemThemeBound = true;
  window
    .matchMedia("(prefers-color-scheme: light)")
    .addEventListener("change", () => {
      if (settingsState.theme === "system") applyAppearance();
    });
}

export async function loadPreferences() {
  bindSystemTheme();
  try {
    const prefs = await invoke<Preferences>("get_preferences");
    settingsState.theme = normalizeTheme(prefs.theme);
    settingsState.accent = normalizeAccent(prefs.accent);
    settingsState.gapless = Boolean(prefs.gapless);
    settingsState.outputDevice = prefs.output_device ?? null;
    settingsState.normalization = normalizeNormalization(prefs.normalization);
    settingsState.crossfade = Boolean(prefs.crossfade);
    settingsState.crossfadeSecs = normalizeCrossfadeSecs(prefs.crossfade_secs);
    settingsState.eqEnabled = Boolean(prefs.eq_enabled);
    settingsState.eqGains = normalizeEqGains(prefs.eq_gains);
    settingsState.autoFetchLyrics = Boolean(prefs.auto_fetch_lyrics);
    settingsState.refreshOnStartup = Boolean(prefs.refresh_on_startup);
    settingsState.watchLibrary = Boolean(prefs.watch_library);
    settingsState.minimizeToTray = prefs.minimize_to_tray !== false;
  } catch (e) {
    console.error("Failed to load preferences:", e);
    notifyError("Failed to load preferences", e);
  }
  settingsState.loaded = true;
  applyAppearance();
  mirrorForPrePaint();
}

export async function persistPreferences() {
  mirrorForPrePaint();
  try {
    await invoke("save_preferences", {
      preferences: {
        theme: settingsState.theme,
        accent: settingsState.accent,
        gapless: settingsState.gapless,
        output_device: settingsState.outputDevice,
        normalization: settingsState.normalization,
        crossfade: settingsState.crossfade,
        crossfade_secs: settingsState.crossfadeSecs,
        eq_enabled: settingsState.eqEnabled,
        eq_gains: settingsState.eqGains.slice(),
        auto_fetch_lyrics: settingsState.autoFetchLyrics,
        refresh_on_startup: settingsState.refreshOnStartup,
        watch_library: settingsState.watchLibrary,
        minimize_to_tray: settingsState.minimizeToTray,
      },
    });
  } catch (e) {
    console.error("Failed to save preferences:", e);
    notifyError("Failed to save preferences", e);
  }
}

export async function setTheme(theme: ThemeMode) {
  settingsState.theme = theme;
  applyAppearance();
  await persistPreferences();
}

export function previewAccent(accent: string) {
  if (!HEX_RE.test(accent)) return;
  settingsState.accent = accent.toLowerCase();
  applyAppearance();
}

export async function setAccent(accent: string) {
  if (!HEX_RE.test(accent)) return;
  settingsState.accent = accent.toLowerCase();
  applyAppearance();
  await persistPreferences();
}

export async function setGapless(enabled: boolean) {
  settingsState.gapless = enabled;
  await persistPreferences();
}

export async function setStoredOutputDevice(device: string | null) {
  settingsState.outputDevice = device;
  await persistPreferences();
}

export async function setNormalization(mode: NormalizationMode) {
  settingsState.normalization = normalizeNormalization(mode);
  await persistPreferences();
}

export async function setCrossfade(enabled: boolean) {
  settingsState.crossfade = enabled;
  await persistPreferences();
}

export async function setCrossfadeSecs(secs: number) {
  settingsState.crossfadeSecs = normalizeCrossfadeSecs(secs);
  await persistPreferences();
}

export async function setEqEnabled(enabled: boolean) {
  settingsState.eqEnabled = enabled;
  await persistPreferences();
}

export function previewEqGain(index: number, value: number) {
  const gains = settingsState.eqGains.slice();
  gains[index] = clampEqGain(value);
  settingsState.eqGains = gains;
  invoke("preview_equalizer", {
    enabled: settingsState.eqEnabled,
    gains: settingsState.eqGains.slice(),
  }).catch(() => {});
}

export async function commitEqGain(index: number, value: number) {
  const gains = settingsState.eqGains.slice();
  gains[index] = clampEqGain(value);
  settingsState.eqGains = gains;
  await persistPreferences();
}

export async function applyEqPreset(gains: readonly number[]) {
  settingsState.eqGains = normalizeEqGains(gains);
  await persistPreferences();
}

export async function resetEq() {
  settingsState.eqGains = EQ_FREQS.map(() => 0);
  await persistPreferences();
}

export async function setAutoFetchLyrics(enabled: boolean) {
  settingsState.autoFetchLyrics = enabled;
  await persistPreferences();
}

export async function setRefreshOnStartup(enabled: boolean) {
  settingsState.refreshOnStartup = enabled;
  await persistPreferences();
}

export async function setWatchLibrary(enabled: boolean) {
  settingsState.watchLibrary = enabled;
  await persistPreferences();
}

export async function setMinimizeToTray(enabled: boolean) {
  settingsState.minimizeToTray = enabled;
  await persistPreferences();
}
