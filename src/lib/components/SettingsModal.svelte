<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import X from "lucide-svelte/icons/x";
  import Folder from "lucide-svelte/icons/folder";
  import FolderOpen from "lucide-svelte/icons/folder-open";
  import RefreshCw from "lucide-svelte/icons/refresh-cw";
  import FileText from "lucide-svelte/icons/file-text";
  import Library from "lucide-svelte/icons/library";
  import Palette from "lucide-svelte/icons/palette";
  import SlidersHorizontal from "lucide-svelte/icons/sliders-horizontal";
  import Database from "lucide-svelte/icons/database";
  import Keyboard from "lucide-svelte/icons/keyboard";
  import Moon from "lucide-svelte/icons/moon";
  import Sun from "lucide-svelte/icons/sun";
  import Monitor from "lucide-svelte/icons/monitor";
  import Check from "lucide-svelte/icons/check";
  import Volume2 from "lucide-svelte/icons/volume-2";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Info from "lucide-svelte/icons/info";
  import Package from "lucide-svelte/icons/package";
  import Download from "lucide-svelte/icons/download";
  import Tags from "lucide-svelte/icons/tags";
  import FolderPicker from "./FolderPicker.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import Select from "./Select.svelte";
  import { libraryState, cancelScan } from "../library.svelte";
  import { trackGenres } from "../libraryFilters";
  import { notify, notifyError } from "../toast.svelte";
  import type { Track } from "../types";
  import {
    settingsState,
    ACCENT_PRESETS,
    setTheme,
    setAccent,
    previewAccent,
    setGapless,
    setCrossfade,
    setCrossfadeSecs,
    setStoredOutputDevice,
    setNormalization,
    setEqEnabled,
    previewEqGain,
    commitEqGain,
    applyEqPreset,
    resetEq,
    setAutoFetchLyrics,
    setRefreshOnStartup,
    setWatchLibrary,
    setMinimizeToTray,
    EQ_FREQS,
    EQ_PRESETS,
    formatEqFreq,
    type ThemeMode,
    type NormalizationMode,
  } from "../settings.svelte";

  let {
    open,
    musicDir = $bindable(""),
    searching = false,
    fetchingLyrics = false,
    lyricsProgress = null,
    trackCount = 0,
    onApplyMusicDir,
    onRescan,
    onFetchLibraryLyrics,
    onTracksUpdated,
    onClose,
  }: {
    open: boolean;
    musicDir?: string;
    searching?: boolean;
    fetchingLyrics?: boolean;
    lyricsProgress?: { done: number; total: number; title: string } | null;
    trackCount?: number;
    onApplyMusicDir: () => void | Promise<void>;
    onRescan: () => void | Promise<void>;
    onFetchLibraryLyrics: () => void | Promise<void>;
    onTracksUpdated?: (tracks: Track[]) => void;
    onClose: () => void;
  } = $props();

  type Tab =
    | "library"
    | "appearance"
    | "playback"
    | "lyrics"
    | "storage"
    | "desktop"
    | "shortcuts";

  const tabs: { id: Tab; label: string; icon: typeof Library }[] = [
    { id: "library", label: "Library", icon: Library },
    { id: "appearance", label: "Appearance", icon: Palette },
    { id: "playback", label: "Playback", icon: SlidersHorizontal },
    { id: "lyrics", label: "Lyrics", icon: FileText },
    { id: "storage", label: "Storage", icon: Database },
    { id: "desktop", label: "Desktop", icon: Package },
    { id: "shortcuts", label: "Shortcuts", icon: Keyboard },
  ];

  const themes: { value: ThemeMode; label: string; icon: typeof Moon }[] = [
    { value: "dark", label: "Dark", icon: Moon },
    { value: "light", label: "Light", icon: Sun },
    { value: "system", label: "System", icon: Monitor },
  ];

  const normalizationOptions = [
    { value: "off", label: "Off" },
    { value: "track", label: "Track (ReplayGain)" },
    { value: "album", label: "Album (ReplayGain)" },
  ];

  let accentPickerOpen = $state(false);
  let accentPickerInitial = $state("#7c5cff");

  function openAccentPicker() {
    accentPickerInitial = settingsState.accent;
    accentPickerOpen = true;
  }

  async function applyAccentPicker(hex: string) {
    await setAccent(hex);
    accentPickerOpen = false;
  }

  function cancelAccentPicker() {
    previewAccent(accentPickerInitial);
    accentPickerOpen = false;
  }

  let eqPreset = $derived.by(() => {
    const match = EQ_PRESETS.find((preset) =>
      preset.gains.every((gain, i) => gain === settingsState.eqGains[i])
    );
    return match?.id ?? "custom";
  });
  let eqPresetOptions = $derived([
    ...(eqPreset === "custom" ? [{ value: "custom", label: "Custom" }] : []),
    ...EQ_PRESETS.map((preset) => ({ value: preset.id, label: preset.name })),
  ]);
  function chooseEqPreset(id: string) {
    const preset = EQ_PRESETS.find((p) => p.id === id);
    if (preset) void applyEqPreset(preset.gains);
  }

  const shortcuts = [
    { keys: ["Space"], label: "Play / pause" },
    { keys: ["←", "→"], label: "Seek back / forward 5 seconds" },
    { keys: ["Ctrl", "←"], label: "Previous track (Ctrl + → for next)" },
    { keys: ["Ctrl", "A"], label: "Select all tracks in the current view" },
    { keys: ["M"], label: "Toggle mini player" },
    { keys: ["Ctrl/⌘", "Click"], label: "Toggle a track in the selection" },
    { keys: ["Shift", "Click"], label: "Select a range of tracks" },
    { keys: ["Esc"], label: "Close menu / dialog, clear selection, exit theater or mini player" },
  ];

  type DeviceEntry = { name: string; is_default: boolean };
  type CacheInfo = { tracks_bytes: number; covers_bytes: number; covers_count: number };
  type LoudnessTrackResult = {
    path: string;
    title: string;
    artist: string;
    album: string;
    ok: boolean;
    error?: string | null;
    track_gain_db?: number | null;
    track_peak?: number | null;
    album_gain_db?: number | null;
    album_peak?: number | null;
    loudness_lufs?: number | null;
    album_lufs?: number | null;
  };
  type LoudnessAnalysisResult = {
    total: number;
    analyzed: number;
    failed: number;
    albums: number;
    tracks: LoudnessTrackResult[];
  };
  type LoudnessApplyFailure = { path: string; title: string; error: string };
  type LoudnessApplyResult = {
    total: number;
    written: number;
    failed: number;
    failures: LoudnessApplyFailure[];
  };
  type LoudnessProgress = {
    phase: "analyze" | "apply";
    done: number;
    total: number;
    title: string;
  };
  type MetadataProposal = {
    path: string;
    title: string;
    artist: string;
    album: string;
    current_genres?: string[] | null;
    current_year?: number | null;
    proposed_genres?: string[] | null;
    proposed_year?: number | null;
    matched_title?: string | null;
    matched_artist?: string | null;
    confidence: number;
    found: boolean;
    error?: string | null;
  };
  type MetadataAnalysisResult = {
    total: number;
    matched: number;
    unmatched: number;
    with_genre: number;
    with_year: number;
    proposals: MetadataProposal[];
  };
  type MetadataApplyFailure = { path: string; title: string; error: string };
  type MetadataApplyResult = {
    total: number;
    updated: number;
    unchanged: number;
    failed: number;
    failures: MetadataApplyFailure[];
    updated_tracks: Track[];
  };
  type MetadataProgress = {
    phase: "analyze" | "apply";
    done: number;
    total: number;
    title: string;
  };
  type InstallStatus = {
    supported: boolean;
    installed: boolean;
    has_artifacts: boolean;
    is_dev_build: boolean;
    running_installed: boolean;
    binary_path: string;
    desktop_entry_path: string;
    icon_path: string;
    data_dir: string;
    cache_dir: string;
  };

  let activeTab = $state<Tab>("library");
  let folderPickerOpen = $state(false);
  let version = $state("");
  let devices = $state<DeviceEntry[]>([]);
  let selectedDevice = $state("");
  let deviceOptions = $derived.by(() => {
    const options = [{ value: "", label: "System default" }];
    if (selectedDevice && !devices.some((d) => d.name === selectedDevice)) {
      options.push({ value: selectedDevice, label: `${selectedDevice} (unavailable)` });
    }
    for (const device of devices) {
      options.push({
        value: device.name,
        label: `${device.name}${device.is_default ? " (default)" : ""}`,
      });
    }
    return options;
  });
  let switchingDevice = $state(false);
  let deviceError = $state("");
  let storage = $state<CacheInfo | null>(null);
  let clearing = $state(false);
  let confirmClear = $state(false);
  let resetting = $state(false);
  let confirmReset = $state(false);
  let resetError = $state("");
  let resetMessage = $state("");
  let cacheError = $state("");
  let cacheMessage = $state("");
  let installStatus = $state<InstallStatus | null>(null);
  let installBusy = $state(false);
  let installError = $state("");
  let installMessage = $state("");
  let confirmUninstall = $state(false);
  let removeDataOnUninstall = $state(false);
  let loudnessProgress = $state<LoudnessProgress | null>(null);
  let loudnessAnalysis = $state<LoudnessAnalysisResult | null>(null);
  let loudnessApplying = $state(false);
  let loudnessAnalysisRunning = $state(false);
  let loudnessConfirmApply = $state(false);
  let loudnessApplyResult = $state<LoudnessApplyResult | null>(null);
  let loudnessError = $state("");
  let loudnessPreviewTracks = $derived(
    loudnessAnalysis ? loudnessAnalysis.tracks.slice(0, 200) : []
  );
  let loudnessBusy = $derived(loudnessAnalysisRunning || loudnessApplying);
  let metadataProgress = $state<MetadataProgress | null>(null);
  let metadataAnalysis = $state<MetadataAnalysisResult | null>(null);
  let metadataRunning = $state(false);
  let metadataApplying = $state(false);
  let metadataConfirmApply = $state(false);
  let metadataOverwrite = $state(false);
  let metadataApplyResult = $state<MetadataApplyResult | null>(null);
  let metadataError = $state("");
  let metadataBusy = $derived(metadataRunning || metadataApplying);
  let scanProgress = $derived(libraryState.scanProgress);
  let metadataPreview = $derived(
    metadataAnalysis ? metadataAnalysis.proposals.slice(0, 200) : []
  );
  function normalizeGenreList(list?: string[] | null): string[] {
    const seen = new Set<string>();
    const result: string[] = [];
    for (const item of list ?? []) {
      const name = item.trim();
      if (!name) continue;
      const key = name.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      result.push(name);
    }
    return result;
  }

  function sameGenreList(a: string[], b: string[]): boolean {
    return (
      a.length === b.length &&
      a.every((value, index) => value.toLowerCase() === b[index].toLowerCase())
    );
  }

  let metadataChangeCount = $derived.by(() => {
    if (!metadataAnalysis) return 0;
    let count = 0;
    for (const p of metadataAnalysis.proposals) {
      if (!p.found) continue;
      const proposedGenres = normalizeGenreList(p.proposed_genres);
      const currentGenres = normalizeGenreList(p.current_genres);
      const year = p.proposed_year ?? 0;
      const currentYear = p.current_year ?? 0;
      const genreChange =
        proposedGenres.length > 0 &&
        !sameGenreList(proposedGenres, currentGenres) &&
        (metadataOverwrite || currentGenres.length === 0);
      const yearChange = year > 0 && year !== currentYear && (metadataOverwrite || !currentYear);
      if (genreChange || yearChange) count++;
    }
    return count;
  });

  let visibleTabs = $derived(
    tabs.filter((tab) => tab.id !== "desktop" || Boolean(installStatus?.supported))
  );
  let installStateLabel = $derived.by(() => {
    if (!installStatus) return "";
    if (installStatus.installed) return "Installed";
    if (installStatus.has_artifacts) return "Incomplete";
    return "Not installed";
  });

  let wasOpen = false;

  onMount(() => {
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const addListener = (registration: Promise<() => void>) => {
      registration.then((fn) => {
        if (disposed) fn();
        else unlisteners.push(fn);
      });
    };
    addListener(
      listen<LoudnessProgress>("loudness:progress", (event) => {
        if (loudnessAnalysisRunning || loudnessApplying) {
          loudnessProgress = event.payload;
        }
      })
    );
    addListener(
      listen<MetadataProgress>("metadata:progress", (event) => {
        if (metadataRunning || metadataApplying) {
          metadataProgress = event.payload;
        }
      })
    );
    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  });

  function formatGain(gain: number | null | undefined): string {
    if (gain == null || !Number.isFinite(gain)) return "—";
    return `${gain >= 0 ? "+" : ""}${gain.toFixed(2)} dB`;
  }

  function loudnessPercent(progress: LoudnessProgress): number {
    if (progress.total <= 0) return 0;
    return Math.min(100, Math.round((progress.done / progress.total) * 100));
  }

  async function runLoudnessAnalysis() {
    if (loudnessBusy || libraryState.tracks.length === 0) return;
    loudnessError = "";
    loudnessAnalysis = null;
    loudnessApplyResult = null;
    loudnessConfirmApply = false;
    loudnessAnalysisRunning = true;
    loudnessProgress = {
      phase: "analyze",
      done: 0,
      total: libraryState.tracks.length,
      title: "",
    };
    try {
      loudnessAnalysis = await invoke<LoudnessAnalysisResult>("analyze_library_loudness", {
        tracks: libraryState.tracks.map((track) => ({
          path: track.path,
          title: track.title,
          artist: track.artist,
          album: track.album,
          album_artist: track.album_artist ?? null,
        })),
      });
    } catch (e) {
      const message = String(e);
      if (message !== "cancelled") {
        loudnessError = message;
        notifyError("Loudness analysis failed", e);
      }
    } finally {
      loudnessAnalysisRunning = false;
      loudnessProgress = null;
    }
  }

  async function cancelLoudnessAnalysis() {
    try {
      await invoke("cancel_loudness_analysis");
    } catch {}
  }

  async function performLoudnessApply() {
    if (!loudnessAnalysis || loudnessBusy) return;
    loudnessError = "";
    loudnessApplying = true;
    loudnessConfirmApply = false;
    loudnessApplyResult = null;
    loudnessProgress = {
      phase: "apply",
      done: 0,
      total: loudnessAnalysis.analyzed,
      title: "",
    };
    try {
      const result = await invoke<LoudnessApplyResult>("apply_loudness_tags");
      loudnessApplyResult = result;
      loudnessAnalysis = null;
      if (result.written > 0) {
        notify(
          `Wrote loudness tags to ${result.written} track${result.written === 1 ? "" : "s"}`,
          result.failed > 0 ? "info" : "success"
        );
      }
      if (result.failed > 0) {
        notifyError(`Could not update ${result.failed} file${result.failed === 1 ? "" : "s"}`);
      }
    } catch (e) {
      loudnessError = String(e);
      notifyError("Applying loudness tags failed", e);
    } finally {
      loudnessApplying = false;
      loudnessProgress = null;
    }
  }

  function discardLoudnessAnalysis() {
    loudnessAnalysis = null;
    loudnessApplyResult = null;
    loudnessConfirmApply = false;
    loudnessError = "";
    invoke("discard_loudness_analysis").catch(() => {});
  }

  function metadataPercent(progress: MetadataProgress): number {
    if (progress.total <= 0) return 0;
    return Math.min(100, Math.round((progress.done / progress.total) * 100));
  }

  async function runMetadataAnalysis() {
    if (metadataBusy || libraryState.tracks.length === 0) return;
    metadataError = "";
    metadataAnalysis = null;
    metadataApplyResult = null;
    metadataConfirmApply = false;
    metadataRunning = true;
    metadataProgress = {
      phase: "analyze",
      done: 0,
      total: libraryState.tracks.length,
      title: "",
    };
    try {
      metadataAnalysis = await invoke<MetadataAnalysisResult>("analyze_library_metadata", {
        tracks: libraryState.tracks.map((track) => ({
          path: track.path,
          title: track.title,
          artist: track.artist,
          album: track.album,
          album_artist: track.album_artist ?? null,
          genre: track.genre ?? null,
          genres: trackGenres(track),
          year: track.year ?? null,
        })),
      });
    } catch (e) {
      const message = String(e);
      if (message !== "cancelled") {
        metadataError = message;
        notifyError("Genre & year analysis failed", e);
      }
    } finally {
      metadataRunning = false;
      metadataProgress = null;
    }
  }

  async function cancelMetadataAnalysis() {
    try {
      await invoke("cancel_metadata_analysis");
    } catch {}
  }

  async function performMetadataApply() {
    if (!metadataAnalysis || metadataBusy) return;
    metadataError = "";
    metadataApplying = true;
    metadataConfirmApply = false;
    metadataApplyResult = null;
    metadataProgress = {
      phase: "apply",
      done: 0,
      total: metadataAnalysis.matched,
      title: "",
    };
    try {
      const result = await invoke<MetadataApplyResult>("apply_library_metadata", {
        overwriteExisting: metadataOverwrite,
      });
      metadataApplyResult = result;
      metadataAnalysis = null;
      if (result.updated_tracks.length > 0) {
        onTracksUpdated?.(result.updated_tracks);
      }
      if (result.updated > 0) {
        notify(
          `Updated genre & year for ${result.updated} track${result.updated === 1 ? "" : "s"}`,
          result.failed > 0 ? "info" : "success"
        );
      } else if (result.failed === 0) {
        notify("No genre or year tags needed changes", "info");
      }
      if (result.failed > 0) {
        notifyError(`Could not update ${result.failed} file${result.failed === 1 ? "" : "s"}`);
      }
    } catch (e) {
      metadataError = String(e);
      notifyError("Updating genre & year tags failed", e);
    } finally {
      metadataApplying = false;
      metadataProgress = null;
    }
  }

  function discardMetadataAnalysis() {
    metadataAnalysis = null;
    metadataApplyResult = null;
    metadataConfirmApply = false;
    metadataError = "";
    invoke("discard_metadata_analysis").catch(() => {});
  }

  async function loadVersion() {
    if (version) return;
    try {
      version = await invoke<string>("get_app_version");
    } catch {}
  }

  async function loadInstallStatus() {
    try {
      installStatus = await invoke<InstallStatus>("get_install_status");
    } catch (e) {
      installError = String(e);
    }
  }

  async function performInstall() {
    if (installBusy) return;
    installBusy = true;
    installError = "";
    installMessage = "";
    try {
      installStatus = await invoke<InstallStatus>("install_app");
      installMessage = "Lokal Music installed. You can launch it from your app menu.";
    } catch (e) {
      installError = String(e);
      await loadInstallStatus();
    } finally {
      installBusy = false;
    }
  }

  async function performUninstall() {
    if (installBusy) return;
    const removeData = removeDataOnUninstall;
    installBusy = true;
    installError = "";
    installMessage = "";
    try {
      installStatus = await invoke<InstallStatus>("uninstall_app", { removeData });
      confirmUninstall = false;
      removeDataOnUninstall = false;
      installMessage = removeData
        ? "Uninstalled. Lokal Music will close now."
        : "Uninstalled. You can close Lokal Music now.";
    } catch (e) {
      installError = String(e);
      await loadInstallStatus();
    } finally {
      installBusy = false;
    }
  }

  async function loadDevices() {
    try {
      devices = await invoke<DeviceEntry[]>("list_output_devices");
    } catch (e) {
      deviceError = String(e);
    }
  }

  async function refreshStorage() {
    try {
      storage = await invoke<CacheInfo>("get_cache_info");
    } catch {}
  }

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true;
      deviceError = "";
      cacheError = "";
      cacheMessage = "";
      resetError = "";
      resetMessage = "";
      confirmClear = false;
      confirmReset = false;
      resetting = false;
      confirmUninstall = false;
      removeDataOnUninstall = false;
      installError = "";
      installMessage = "";
      selectedDevice = settingsState.outputDevice ?? "";
      void loadVersion();
      void loadDevices();
      void refreshStorage();
      void loadInstallStatus();
    }
    if (!open) {
      wasOpen = false;
      accentPickerOpen = false;
    }
  });

  $effect(() => {
    if (installStatus && !installStatus.supported && activeTab === "desktop") {
      activeTab = "library";
    }
  });

  function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  async function changeDevice(next: string) {
    if (switchingDevice) return;
    const prev = selectedDevice;
    selectedDevice = next;
    switchingDevice = true;
    deviceError = "";
    try {
      await invoke("set_output_device", { name: next || null });
      await setStoredOutputDevice(next || null);
      window.dispatchEvent(new Event("lokalmusic:output-changed"));
    } catch (e) {
      deviceError = String(e);
      selectedDevice = prev;
    } finally {
      switchingDevice = false;
    }
  }

  async function performClearCache() {
    if (clearing) return;
    clearing = true;
    cacheError = "";
    cacheMessage = "";
    try {
      await invoke("clear_cache");
      await onRescan();
      await refreshStorage();
      cacheMessage = "Cache cleared and library rebuilt.";
      confirmClear = false;
    } catch (e) {
      cacheError = String(e);
    } finally {
      clearing = false;
    }
  }

  async function performResetData() {
    if (resetting) return;
    resetting = true;
    resetError = "";
    resetMessage = "";
    try {
      await invoke("reset_app_data");
      resetMessage = "App data cleared. Lokal Music will close now.";
      confirmReset = false;
    } catch (e) {
      resetError = String(e);
      resetting = false;
    }
  }

  function selectFolder(path: string) {
    musicDir = path;
    folderPickerOpen = false;
  }
</script>

{#if open}
  <div
    class="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 backdrop-blur-sm"
    onclick={onClose}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      class="w-[48rem] max-w-[calc(100vw-2rem)] h-[34rem] max-h-[calc(100vh-3rem)] rounded-xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl flex overflow-hidden"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === "Escape") onClose();
        e.stopPropagation();
      }}
    >
      <aside class="w-44 shrink-0 border-r border-[var(--border)] bg-[var(--bg)]/40 flex flex-col">
        <div class="px-4 h-14 flex items-center text-sm font-semibold shrink-0">Settings</div>
        <nav class="px-2.5 space-y-0.5 flex-1">
          {#each visibleTabs as tab}
            <button
              onclick={() => (activeTab = tab.id)}
              class="w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-xs transition {activeTab === tab.id
                ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
                : 'text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)]'}"
            >
              <tab.icon size={14} />
              {tab.label}
            </button>
          {/each}
        </nav>
        <div class="px-4 py-3 flex items-center gap-2 text-[10px] text-[var(--muted)] shrink-0">
          <img src="/icon.png" alt="" class="w-4 h-4 shrink-0 object-contain" />
          <span>Lokal Music{version ? ` v${version}` : ""}</span>
        </div>
      </aside>

      <section class="flex-1 min-w-0 flex flex-col">
        <div class="h-14 px-5 flex items-center justify-between border-b border-[var(--border)] shrink-0">
          <div class="text-sm font-semibold">{tabs.find((t) => t.id === activeTab)?.label}</div>
          <button
            onclick={onClose}
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
            title="Close"
          >
            <X size={15} />
          </button>
        </div>

        <div class="flex-1 min-h-0 overflow-y-auto p-5">
          {#if activeTab === "library"}
            <div class="space-y-5">
              <div>
                <label class="block text-[11px] text-[var(--muted)] mb-1.5" for="music-dir-input">
                  Music folder
                </label>
                <div class="flex items-center gap-2">
                  <div class="relative flex-1">
                    <Folder
                      size={13}
                      class="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--muted)] pointer-events-none"
                    />
                    <input
                      id="music-dir-input"
                      type="text"
                      bind:value={musicDir}
                      onkeydown={(e) => {
                        if (e.key === "Enter" && !searching) onApplyMusicDir();
                      }}
                      class="w-full bg-[var(--bg)] border border-[var(--border)] rounded-lg pl-8 pr-2.5 py-1.5 text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)]"
                      placeholder="/path/to/music"
                    />
                  </div>
                  <button
                    onclick={() => (folderPickerOpen = true)}
                    class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                  >
                    <FolderOpen size={13} />
                    Browse
                  </button>
                  <button
                    onclick={onApplyMusicDir}
                    disabled={searching}
                    class="px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-50 shrink-0"
                  >
                    Apply
                  </button>
                </div>
                <div class="text-[11px] text-[var(--muted)] mt-1.5">
                  Press Enter to apply and rescan the folder.
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)] tabular-nums">
                      {trackCount} tracks indexed
                    </div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      {#if settingsState.watchLibrary}
                        Watching for file changes automatically.
                      {:else}
                        Rescan if files were added, removed, or retagged.
                      {/if}
                    </div>
                  </div>
                  {#if searching}
                    <button
                      onclick={cancelScan}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                    >
                      Cancel scan
                    </button>
                  {:else}
                    <button
                      onclick={onRescan}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                    >
                      <RefreshCw size={13} />
                      Rescan
                    </button>
                  {/if}
                </div>
                {#if searching && scanProgress}
                  <div class="mt-3">
                    <div class="flex items-center justify-between text-[11px] text-[var(--muted)] mb-1.5">
                      <span class="truncate">
                        {#if scanProgress.phase === "discovering"}
                          Finding audio files…
                        {:else}
                          Reading metadata{scanProgress.path ? `: ${scanProgress.path.split(/[\\/]/).pop()}` : ""}
                        {/if}
                      </span>
                      <span class="tabular-nums shrink-0 ml-2">
                        {#if scanProgress.total > 0}
                          {scanProgress.done}/{scanProgress.total}
                        {:else}
                          {scanProgress.done}
                        {/if}
                      </span>
                    </div>
                    <div class="h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                      <div
                        class="h-full bg-[var(--accent)] transition-all"
                        style="width: {scanProgress.total > 0
                          ? Math.min(100, Math.round((scanProgress.done / scanProgress.total) * 100))
                          : 0}%"
                      ></div>
                    </div>
                    {#if scanProgress.added > 0 || scanProgress.updated > 0 || scanProgress.removed > 0 || scanProgress.unchanged > 0}
                      <div class="mt-1.5 text-[10px] text-[var(--muted)] tabular-nums">
                        {scanProgress.added} added · {scanProgress.updated} updated · {scanProgress.removed} removed · {scanProgress.unchanged} unchanged
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 space-y-3">
                <div class="flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Refresh on startup</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      Incrementally check the music folder for new, changed, or removed files when Lokal Music opens.
                    </div>
                  </div>
                  <button
                    role="switch"
                    aria-checked={settingsState.refreshOnStartup}
                    aria-label="Refresh library on startup"
                    onclick={() => void setRefreshOnStartup(!settingsState.refreshOnStartup)}
                    class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.refreshOnStartup
                      ? 'bg-[var(--accent)]'
                      : 'bg-[var(--border)]'}"
                  >
                    <span
                      class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.refreshOnStartup
                        ? 'translate-x-4'
                        : 'translate-x-0'}"
                    ></span>
                  </button>
                </div>
                <div class="flex items-center justify-between gap-3 border-t border-[var(--border)] pt-3">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Watch music folder</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      Automatically update the library while Lokal Music is open when files or folder artwork change.
                    </div>
                  </div>
                  <button
                    role="switch"
                    aria-checked={settingsState.watchLibrary}
                    aria-label="Watch music folder for changes"
                    onclick={() => void setWatchLibrary(!settingsState.watchLibrary)}
                    class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.watchLibrary
                      ? 'bg-[var(--accent)]'
                      : 'bg-[var(--border)]'}"
                  >
                    <span
                      class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.watchLibrary
                        ? 'translate-x-4'
                        : 'translate-x-0'}"
                    ></span>
                  </button>
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-start justify-between gap-3">
                  <div class="min-w-0">
                    <div class="flex items-center gap-2">
                      <Tags size={14} class="text-[var(--muted)]" />
                      <div class="text-xs text-[var(--text)]">Automatic genre & year</div>
                    </div>
                    <div class="text-[11px] text-[var(--muted)] mt-1">
                      Looks up each album in the Deezer catalog to find its genres and release year.
                      Review the matches before writing them to your files.
                    </div>
                  </div>
                  {#if metadataRunning}
                    <button
                      onclick={cancelMetadataAnalysis}
                      class="px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                    >
                      Cancel
                    </button>
                  {:else}
                    <button
                      onclick={runMetadataAnalysis}
                      disabled={metadataBusy || trackCount === 0}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 shrink-0"
                    >
                      <RefreshCw size={13} class={metadataApplying ? "animate-spin" : ""} />
                      {metadataApplying
                        ? "Applying…"
                        : metadataAnalysis
                          ? "Analyze again"
                          : "Analyze library"}
                    </button>
                  {/if}
                </div>

                {#if metadataProgress}
                  <div class="mt-3">
                    <div class="flex items-center justify-between text-[11px] text-[var(--muted)] mb-1.5">
                      <span class="truncate">
                        {metadataProgress.phase === "apply" ? "Writing tags" : "Looking up catalog"}
                        {metadataProgress.title ? `: ${metadataProgress.title}` : ""}
                      </span>
                      <span class="tabular-nums shrink-0 ml-2">
                        {metadataProgress.done}/{metadataProgress.total}
                      </span>
                    </div>
                    <div class="h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                      <div
                        class="h-full bg-[var(--accent)] transition-all"
                        style="width: {metadataPercent(metadataProgress)}%"
                      ></div>
                    </div>
                  </div>
                {/if}

                {#if metadataAnalysis}
                  <div class="mt-3 rounded-lg border border-[var(--border)] bg-[var(--panel)] p-3">
                    <div class="text-xs text-[var(--text)]">Lookup complete</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      {metadataAnalysis.matched} of {metadataAnalysis.total} tracks matched
                      · {metadataAnalysis.with_genre} genre{metadataAnalysis.with_genre === 1 ? "" : "s"}
                      · {metadataAnalysis.with_year} year{metadataAnalysis.with_year === 1 ? "" : "s"}
                      {#if metadataAnalysis.unmatched > 0}
                        · {metadataAnalysis.unmatched} unmatched
                      {/if}
                    </div>

                    {#if metadataAnalysis.proposals.length > 0}
                      <div class="mt-2 max-h-44 overflow-y-auto rounded-md border border-[var(--border)] divide-y divide-[var(--border)] text-[10px]">
                        {#each metadataPreview as proposal (proposal.path)}
                          <div class="px-2 py-1.5">
                            <div class="flex items-start justify-between gap-2">
                              <div class="min-w-0">
                                <div class="truncate text-[var(--text)]">
                                  {proposal.title || proposal.path}
                                </div>
                                <div class="truncate text-[var(--muted)]">
                                  {proposal.artist}{proposal.album ? ` · ${proposal.album}` : ""}
                                </div>
                              </div>
                              {#if proposal.found}
                                <div class="shrink-0 text-right tabular-nums text-[var(--muted)]">
                                  <div>
                                    Genres: {normalizeGenreList(proposal.current_genres).join(", ") || "—"} → {normalizeGenreList(proposal.proposed_genres).join(", ") || "—"}
                                  </div>
                                  <div>
                                    Year: {proposal.current_year || "—"} → {proposal.proposed_year || "—"}
                                  </div>
                                </div>
                              {:else}
                                <div class="shrink-0 text-[var(--muted)]">
                                  {proposal.error ? "Lookup failed" : "No match"}
                                </div>
                              {/if}
                            </div>
                            {#if !proposal.found && proposal.error}
                              <div class="text-red-400 mt-0.5 break-words">{proposal.error}</div>
                            {/if}
                          </div>
                        {/each}
                      </div>
                      {#if metadataAnalysis.proposals.length > metadataPreview.length}
                        <div class="text-[10px] text-[var(--muted)] mt-1">
                          Showing first {metadataPreview.length} of {metadataAnalysis.proposals.length} results.
                        </div>
                      {/if}
                    {/if}

                    <div class="mt-3 flex items-center justify-between gap-3 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2.5 py-2">
                      <div class="min-w-0">
                        <div class="text-[11px] text-[var(--text)]">Overwrite existing values</div>
                        <div class="text-[10px] text-[var(--muted)]">
                          Off: only missing genre and year fields are filled.
                        </div>
                      </div>
                      <button
                        role="switch"
                        aria-checked={metadataOverwrite}
                        aria-label="Overwrite existing genre and year values"
                        onclick={() => {
                          metadataOverwrite = !metadataOverwrite;
                          metadataConfirmApply = false;
                        }}
                        disabled={metadataBusy}
                        class="relative w-9 h-5 rounded-full transition shrink-0 disabled:opacity-50 {metadataOverwrite
                          ? 'bg-[var(--accent)]'
                          : 'bg-[var(--border)]'}"
                      >
                        <span
                          class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {metadataOverwrite
                            ? 'translate-x-4'
                            : 'translate-x-0'}"
                        ></span>
                      </button>
                    </div>

                    {#if metadataConfirmApply && metadataChangeCount > 0}
                      <div class="mt-3 rounded-md border border-red-400/30 bg-red-400/10 p-2.5">
                        <div class="text-[11px] text-[var(--text)]">
                          {#if metadataOverwrite}
                            Overwrite genre/year tags in {metadataChangeCount} track{metadataChangeCount === 1
                              ? ""
                              : "s"}?
                          {:else}
                            Fill missing genre/year tags in {metadataChangeCount} track{metadataChangeCount === 1
                              ? ""
                              : "s"}?
                          {/if}
                        </div>
                        <div class="text-[11px] text-[var(--muted)] mt-0.5">
                          Tags are written directly into the audio files. Other metadata is preserved,
                          and this cannot be undone.
                        </div>
                        <div class="mt-2 flex items-center justify-end gap-1.5">
                          <button
                            onclick={() => (metadataConfirmApply = false)}
                            disabled={metadataApplying}
                            class="px-2.5 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                          >
                            Cancel
                          </button>
                          <button
                            onclick={performMetadataApply}
                            disabled={metadataApplying}
                            class="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-red-500/20 text-red-400 hover:bg-red-500/30 transition disabled:opacity-50"
                          >
                            {metadataApplying ? "Applying…" : "Write tags"}
                          </button>
                        </div>
                      </div>
                    {:else}
                      <div class="mt-3 flex items-center justify-between gap-2">
                        <div class="text-[10px] text-[var(--muted)]">
                          {#if metadataChangeCount === 0}
                            Nothing to update with the current options.
                          {:else}
                            {metadataChangeCount} track{metadataChangeCount === 1 ? "" : "s"} would change.
                          {/if}
                        </div>
                        <div class="flex items-center gap-1.5 shrink-0">
                          <button
                            onclick={discardMetadataAnalysis}
                            disabled={metadataBusy}
                            class="px-2.5 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                          >
                            Discard
                          </button>
                          <button
                            onclick={() => (metadataConfirmApply = true)}
                            disabled={metadataBusy || metadataChangeCount === 0}
                            class="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-[var(--accent)] text-white hover:brightness-110 transition disabled:opacity-50"
                          >
                            Apply changes
                          </button>
                        </div>
                      </div>
                    {/if}
                  </div>
                {/if}

                {#if metadataApplyResult}
                  <div class="mt-3 rounded-md border border-emerald-400/20 bg-emerald-400/5 p-2.5 text-[11px]">
                    <div class="text-[var(--text)]">
                      {#if metadataApplyResult.updated === 0 && metadataApplyResult.failed === 0}
                        No files needed changes; {metadataApplyResult.unchanged} track{metadataApplyResult.unchanged === 1
                          ? ""
                          : "s"} already up to date.
                      {:else}
                        Updated {metadataApplyResult.updated} track{metadataApplyResult.updated === 1
                          ? ""
                          : "s"} ({metadataApplyResult.unchanged} unchanged
                        {#if metadataApplyResult.failed > 0}
                          , {metadataApplyResult.failed} failed
                        {/if}).
                      {/if}
                    </div>
                    {#if metadataApplyResult.failures.length > 0}
                      <div class="mt-2 max-h-32 overflow-y-auto space-y-1">
                        {#each metadataApplyResult.failures as failure (failure.path)}
                          <div class="text-red-400 break-words">
                            <span class="text-[var(--text)]">{failure.title || failure.path}:</span>
                            {failure.error}
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}

                {#if metadataError}
                  <div class="mt-2 text-[11px] text-red-400 break-words">{metadataError}</div>
                {/if}
              </div>

              <div class="flex items-start gap-2 text-[11px] text-[var(--muted)] rounded-lg border border-[var(--border)] p-3">
                <Info size={13} class="mt-0.5 shrink-0" />
                <div>
                  Lokal Music reads embedded tags and cover art from audio files. Supported formats:
                  MP3, FLAC, OGG, M4A, and WAV. The default folder is{" "}
                  <code class="text-[var(--text)]">~/Music</code>.
                </div>
              </div>
            </div>
          {:else if activeTab === "appearance"}
            <div class="space-y-6">
              <div>
                <div class="text-[11px] text-[var(--muted)] uppercase tracking-wider mb-2">
                  Theme
                </div>
                <div class="grid grid-cols-3 gap-2">
                  {#each themes as option}
                    <button
                      onclick={() => setTheme(option.value)}
                      class="flex flex-col items-center gap-2 px-3 py-3 rounded-lg border transition {settingsState.theme ===
                      option.value
                        ? 'border-[var(--accent)] bg-[var(--accent)]/10 text-[var(--accent)]'
                        : 'border-[var(--border)] bg-[var(--bg)] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)]/50'}"
                    >
                      <option.icon size={18} />
                      <span class="text-xs">{option.label}</span>
                    </button>
                  {/each}
                </div>
                <div class="text-[11px] text-[var(--muted)] mt-2">
                  System follows your desktop's light or dark preference.
                </div>
              </div>

              <div>
                <div class="text-[11px] text-[var(--muted)] uppercase tracking-wider mb-2">
                  Accent color
                </div>
                <div class="flex flex-wrap items-center gap-2.5">
                  {#each ACCENT_PRESETS as preset}
                    <button
                      onclick={() => setAccent(preset.value)}
                      class="w-8 h-8 rounded-full flex items-center justify-center border-2 transition {settingsState.accent.toLowerCase() ===
                      preset.value.toLowerCase()
                        ? 'border-[var(--text)]'
                        : 'border-transparent hover:scale-105'}"
                      style="background: {preset.value};"
                      title={preset.name}
                      aria-label={preset.name}
                    >
                      {#if settingsState.accent.toLowerCase() === preset.value.toLowerCase()}
                        <Check size={14} class="text-white" />
                      {/if}
                    </button>
                  {/each}
                  <button
                    type="button"
                    onclick={openAccentPicker}
                    class="w-8 h-8 rounded-full flex items-center justify-center border transition {accentPickerOpen
                      ? 'border-[var(--text)]'
                      : 'border-[var(--border)] hover:scale-105'}"
                    style="background: conic-gradient(#ff0000, #ffff00, #00ff00, #00ffff, #0000ff, #ff00ff, #ff0000);"
                    title="Custom color"
                    aria-label="Custom accent color"
                  >
                    <span
                      class="w-4 h-4 rounded-full border-2 border-[var(--panel)]"
                      style="background: {settingsState.accent};"
                    ></span>
                  </button>
                </div>
                <div class="text-[11px] text-[var(--muted)] mt-2">
                  Pick a preset or choose any custom color. Changes apply instantly.
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 flex items-center justify-between gap-4">
                <div class="min-w-0">
                  <div class="text-xs text-[var(--text)]">Minimize to tray</div>
                  <div class="text-[11px] text-[var(--muted)] mt-0.5">
                    Show the tray icon and hide Lokal Music to it when minimized. The tray menu can
                    show the window and control playback.
                  </div>
                </div>
                <button
                  role="switch"
                  aria-checked={settingsState.minimizeToTray}
                  aria-label="Minimize to tray"
                  onclick={() => setMinimizeToTray(!settingsState.minimizeToTray)}
                  class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.minimizeToTray
                    ? 'bg-[var(--accent)]'
                    : 'bg-[var(--border)]'}"
                >
                  <span
                    class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.minimizeToTray
                      ? 'translate-x-4'
                      : 'translate-x-0'}"
                  ></span>
                </button>
              </div>
            </div>
          {:else if activeTab === "playback"}
            <div class="space-y-4">
              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 flex items-center justify-between gap-4">
                <div class="min-w-0">
                  <div class="text-xs text-[var(--text)]">Gapless playback</div>
                  <div class="text-[11px] text-[var(--muted)] mt-0.5">
                    Preload the next track in the queue so transitions have no silence.
                  </div>
                </div>
                <button
                  role="switch"
                  aria-checked={settingsState.gapless}
                  aria-label="Gapless playback"
                  onclick={() => setGapless(!settingsState.gapless)}
                  class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.gapless
                    ? 'bg-[var(--accent)]'
                    : 'bg-[var(--border)]'}"
                >
                  <span
                    class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.gapless
                      ? 'translate-x-4'
                      : 'translate-x-0'}"
                  ></span>
                </button>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center justify-between gap-4">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Crossfade</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      Blend the end of the current track into the start of the next one. Takes
                      precedence over gapless playback.
                    </div>
                  </div>
                  <button
                    role="switch"
                    aria-checked={settingsState.crossfade}
                    aria-label="Crossfade"
                    onclick={() => setCrossfade(!settingsState.crossfade)}
                    class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.crossfade
                      ? 'bg-[var(--accent)]'
                      : 'bg-[var(--border)]'}"
                  >
                    <span
                      class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.crossfade
                        ? 'translate-x-4'
                        : 'translate-x-0'}"
                    ></span>
                  </button>
                </div>
                <div class="mt-3 flex items-center gap-3 {settingsState.crossfade ? '' : 'opacity-50'}">
                  <span class="text-[11px] text-[var(--muted)] shrink-0">Duration</span>
                  <input
                    type="range"
                    min="1"
                    max="12"
                    step="1"
                    value={settingsState.crossfadeSecs}
                    disabled={!settingsState.crossfade}
                    aria-label="Crossfade duration"
                    style="--pct: {((settingsState.crossfadeSecs - 1) / 11) * 100}%"
                    oninput={(e) => {
                      settingsState.crossfadeSecs = Number(e.currentTarget.value);
                    }}
                    onchange={(e) => setCrossfadeSecs(Number(e.currentTarget.value))}
                    class="flex-1"
                  />
                  <span class="text-xs text-[var(--text)] tabular-nums w-8 text-right shrink-0">
                    {settingsState.crossfadeSecs}s
                  </span>
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center gap-2 mb-2">
                  <Volume2 size={14} class="text-[var(--muted)]" />
                  <div class="text-xs text-[var(--text)]">Volume normalization</div>
                </div>
                <Select
                  value={settingsState.normalization}
                  options={normalizationOptions}
                  ariaLabel="Volume normalization"
                  onchange={(value) => setNormalization(value as NormalizationMode)}
                />
                <div class="text-[11px] text-[var(--muted)] mt-2">
                  Applies ReplayGain tags embedded in your files. Track keeps every song at
                  the same loudness; Album preserves relative loudness across an album.
                  Files without tags play unchanged, and peak tags prevent clipping.
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-start justify-between gap-3">
                  <div class="min-w-0">
                    <div class="flex items-center gap-2">
                      <Volume2 size={14} class="text-[var(--muted)]" />
                      <div class="text-xs text-[var(--text)]">ReplayGain loudness tags</div>
                    </div>
                    <div class="text-[11px] text-[var(--muted)] mt-1">
                      Measures every track with one consistent ReplayGain reference, then writes
                      fresh track and album tags. Existing ReplayGain and R128 tags are replaced.
                    </div>
                  </div>
                  {#if loudnessAnalysisRunning}
                    <button
                      onclick={cancelLoudnessAnalysis}
                      class="px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                    >
                      Cancel
                    </button>
                  {:else}
                    <button
                      onclick={runLoudnessAnalysis}
                      disabled={loudnessBusy || trackCount === 0}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 shrink-0"
                    >
                      <RefreshCw size={13} class={loudnessApplying ? "animate-spin" : ""} />
                      {loudnessApplying
                        ? "Applying…"
                        : loudnessAnalysis
                          ? "Analyze again"
                          : "Analyze library"}
                    </button>
                  {/if}
                </div>

                {#if loudnessProgress}
                  <div class="mt-3">
                    <div class="flex items-center justify-between text-[11px] text-[var(--muted)] mb-1.5">
                      <span class="truncate">
                        {loudnessProgress.phase === "apply" ? "Writing tags" : "Analyzing"}
                        {loudnessProgress.title ? `: ${loudnessProgress.title}` : ""}
                      </span>
                      <span class="tabular-nums shrink-0 ml-2">
                        {loudnessProgress.done}/{loudnessProgress.total}
                      </span>
                    </div>
                    <div class="h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                      <div
                        class="h-full bg-[var(--accent)] transition-all"
                        style="width: {loudnessPercent(loudnessProgress)}%"
                      ></div>
                    </div>
                  </div>
                {/if}

                {#if loudnessAnalysis}
                  <div class="mt-3 rounded-lg border border-[var(--border)] bg-[var(--panel)] p-3">
                    <div class="text-xs text-[var(--text)]">Analysis complete</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      {loudnessAnalysis.analyzed} of {loudnessAnalysis.total} tracks measured
                      {#if loudnessAnalysis.albums > 0}
                        · {loudnessAnalysis.albums} album{loudnessAnalysis.albums === 1 ? "" : "s"} with album gain
                      {/if}
                      {#if loudnessAnalysis.failed > 0}
                        · {loudnessAnalysis.failed} failed
                      {/if}
                    </div>

                    {#if loudnessAnalysis.tracks.length > 0}
                      <div class="mt-2 max-h-36 overflow-y-auto rounded-md border border-[var(--border)] divide-y divide-[var(--border)] text-[10px]">
                        {#each loudnessPreviewTracks as track (track.path)}
                          <div class="flex items-center justify-between gap-2 px-2 py-1.5">
                            <div class="min-w-0">
                              <div class="truncate text-[var(--text)]">{track.title || track.path}</div>
                              {#if track.ok}
                                <div class="truncate text-[var(--muted)]">
                                  {track.artist}{track.album ? ` · ${track.album}` : ""}
                                </div>
                              {:else}
                                <div class="truncate text-red-400" title={track.error ?? ""}>
                                  {track.error ?? "Analysis failed"}
                                </div>
                              {/if}
                            </div>
                            {#if track.ok}
                              <div class="shrink-0 text-right tabular-nums text-[var(--muted)]">
                                <div>Track {formatGain(track.track_gain_db)}</div>
                                {#if track.album_gain_db != null}
                                  <div>Album {formatGain(track.album_gain_db)}</div>
                                {/if}
                              </div>
                            {/if}
                          </div>
                        {/each}
                      </div>
                      {#if loudnessAnalysis.tracks.length > loudnessPreviewTracks.length}
                        <div class="text-[10px] text-[var(--muted)] mt-1">
                          Showing first {loudnessPreviewTracks.length} of {loudnessAnalysis.tracks.length} results.
                        </div>
                      {/if}
                    {/if}

                    {#if loudnessAnalysis.analyzed > 0}
                      {#if loudnessConfirmApply}
                        <div class="mt-3 rounded-md border border-red-400/30 bg-red-400/10 p-2.5">
                          <div class="text-[11px] text-[var(--text)]">
                            Replace loudness tags in {loudnessAnalysis.analyzed} file{loudnessAnalysis.analyzed === 1
                              ? ""
                              : "s"}?
                          </div>
                          <div class="text-[11px] text-[var(--muted)] mt-0.5">
                            Existing ReplayGain and R128 tags will be removed and new tags written.
                            This cannot be undone.
                          </div>
                          <div class="mt-2 flex items-center justify-end gap-1.5">
                            <button
                              onclick={() => (loudnessConfirmApply = false)}
                              disabled={loudnessApplying}
                              class="px-2.5 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                            >
                              Cancel
                            </button>
                            <button
                              onclick={performLoudnessApply}
                              disabled={loudnessApplying}
                              class="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-red-500/20 text-red-400 hover:bg-red-500/30 transition disabled:opacity-50"
                            >
                              {loudnessApplying ? "Applying…" : "Apply tags"}
                            </button>
                          </div>
                        </div>
                      {:else}
                        <div class="mt-3 flex items-center justify-end gap-1.5">
                          <button
                            onclick={discardLoudnessAnalysis}
                            disabled={loudnessBusy}
                            class="px-2.5 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                          >
                            Discard
                          </button>
                          <button
                            onclick={() => (loudnessConfirmApply = true)}
                            disabled={loudnessBusy}
                            class="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-[var(--accent)] text-white hover:brightness-110 transition disabled:opacity-50"
                          >
                            Apply tags
                          </button>
                        </div>
                      {/if}
                    {/if}
                  </div>
                {/if}

                {#if loudnessApplyResult}
                  <div class="mt-3 rounded-md border border-emerald-400/20 bg-emerald-400/5 p-2.5 text-[11px]">
                    <div class="text-[var(--text)]">
                      {#if loudnessApplyResult.failed === 0}
                        Wrote loudness tags to {loudnessApplyResult.written} track{loudnessApplyResult.written === 1
                          ? ""
                          : "s"}.
                      {:else}
                        Wrote loudness tags to {loudnessApplyResult.written} of {loudnessApplyResult.total}
                        tracks; {loudnessApplyResult.failed} failed.
                      {/if}
                    </div>
                    {#if loudnessApplyResult.failures.length > 0}
                      <div class="mt-2 max-h-32 overflow-y-auto space-y-1">
                        {#each loudnessApplyResult.failures as failure (failure.path)}
                          <div class="text-red-400 break-words">
                            <span class="text-[var(--text)]">{failure.title || failure.path}:</span>
                            {failure.error}
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}

                {#if loudnessError}
                  <div class="mt-2 text-[11px] text-red-400 break-words">{loudnessError}</div>
                {/if}
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center justify-between gap-4">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Equalizer</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      10-band graphic EQ applied during playback.
                    </div>
                  </div>
                  <button
                    role="switch"
                    aria-checked={settingsState.eqEnabled}
                    aria-label="Equalizer"
                    onclick={() => setEqEnabled(!settingsState.eqEnabled)}
                    class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.eqEnabled
                      ? 'bg-[var(--accent)]'
                      : 'bg-[var(--border)]'}"
                  >
                    <span
                      class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.eqEnabled
                        ? 'translate-x-4'
                        : 'translate-x-0'}"
                    ></span>
                  </button>
                </div>

                <div class="mt-3 flex items-center gap-2 {settingsState.eqEnabled ? '' : 'opacity-60'}">
                  <div class="flex-1 min-w-0">
                    <Select
                      value={eqPreset}
                      options={eqPresetOptions}
                      disabled={!settingsState.eqEnabled}
                      ariaLabel="Equalizer preset"
                      onchange={chooseEqPreset}
                    />
                  </div>
                  <button
                    onclick={() => resetEq()}
                    disabled={!settingsState.eqEnabled}
                    class="px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 shrink-0"
                  >
                    Reset
                  </button>
                </div>

                <div class="mt-3 grid grid-cols-2 gap-x-5 gap-y-1.5 {settingsState.eqEnabled ? '' : 'opacity-50'}">
                  {#each EQ_FREQS as freq, i}
                    <div class="flex items-center gap-2">
                      <span class="text-[10px] text-[var(--muted)] w-8 shrink-0 tabular-nums">
                        {formatEqFreq(freq)}
                      </span>
                      <input
                        type="range"
                        min="-12"
                        max="12"
                        step="1"
                        value={settingsState.eqGains[i]}
                        disabled={!settingsState.eqEnabled}
                        aria-label="{formatEqFreq(freq)} Hz gain"
                        style="--pct: {((settingsState.eqGains[i] + 12) / 24) * 100}%"
                        oninput={(e) => previewEqGain(i, Number(e.currentTarget.value))}
                        onchange={(e) => commitEqGain(i, Number(e.currentTarget.value))}
                        class="flex-1 min-w-0"
                      />
                      <span class="text-[10px] text-[var(--muted)] w-10 text-right tabular-nums shrink-0">
                        {settingsState.eqGains[i] > 0 ? "+" : ""}{settingsState.eqGains[i]} dB
                      </span>
                    </div>
                  {/each}
                </div>
                <div class="text-[10px] text-[var(--muted)] mt-2">
                  Automatic headroom is applied so boosted bands don't clip.
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center gap-2 mb-2">
                  <Volume2 size={14} class="text-[var(--muted)]" />
                  <div class="text-xs text-[var(--text)]">Output device</div>
                  {#if switchingDevice}
                    <span class="text-[10px] text-[var(--muted)] ml-auto">Switching…</span>
                  {/if}
                </div>
                <div class="flex items-center gap-2">
                  <div class="flex-1 min-w-0">
                    <Select
                      value={selectedDevice}
                      options={deviceOptions}
                      disabled={switchingDevice}
                      ariaLabel="Output device"
                      onchange={changeDevice}
                    />
                  </div>
                  <button
                    onclick={() => loadDevices()}
                    class="w-8 h-8 rounded-lg flex items-center justify-center border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition shrink-0"
                    title="Refresh devices"
                  >
                    <RefreshCw size={13} />
                  </button>
                </div>
                {#if deviceError}
                  <div class="text-[11px] text-red-400 mt-2 break-words">{deviceError}</div>
                {/if}
                <div class="text-[11px] text-[var(--muted)] mt-2">
                  Playback continues on the new device from the current position.
                </div>
              </div>
            </div>
          {:else if activeTab === "lyrics"}
            <div class="space-y-4">
            <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 flex items-center justify-between gap-4">
              <div class="min-w-0">
                <div class="text-xs text-[var(--text)]">Auto-fetch lyrics</div>
                <div class="text-[11px] text-[var(--muted)] mt-0.5">
                  When a track starts and has no .lrc file, look up lyrics from LRCLIB and save
                  them next to the audio file.
                </div>
              </div>
              <button
                role="switch"
                aria-checked={settingsState.autoFetchLyrics}
                aria-label="Auto-fetch lyrics"
                onclick={() => setAutoFetchLyrics(!settingsState.autoFetchLyrics)}
                class="relative w-9 h-5 rounded-full transition shrink-0 {settingsState.autoFetchLyrics
                  ? 'bg-[var(--accent)]'
                  : 'bg-[var(--border)]'}"
              >
                <span
                  class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform {settingsState.autoFetchLyrics
                    ? 'translate-x-4'
                    : 'translate-x-0'}"
                ></span>
              </button>
            </div>
            <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
              <div class="flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <div class="text-xs text-[var(--text)]">Fetch lyrics for library</div>
                  <div class="text-[11px] text-[var(--muted)] mt-0.5">
                    Downloads missing .lrc files from LRCLIB, next to each audio file.
                  </div>
                </div>
                <button
                  onclick={onFetchLibraryLyrics}
                  disabled={fetchingLyrics || trackCount === 0}
                  class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 shrink-0"
                >
                  <FileText size={13} />
                  {fetchingLyrics ? "Fetching…" : "Fetch"}
                </button>
              </div>
              {#if lyricsProgress}
                <div class="mt-3">
                  <div class="flex items-center justify-between text-[11px] text-[var(--muted)] mb-1.5">
                    <span class="truncate">{lyricsProgress.title}</span>
                    <span class="tabular-nums shrink-0 ml-2">
                      {lyricsProgress.done}/{lyricsProgress.total}
                    </span>
                  </div>
                  <div class="h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                    <div
                      class="h-full bg-[var(--accent)] transition-all"
                      style="width: {lyricsProgress.total > 0
                        ? Math.round((lyricsProgress.done / lyricsProgress.total) * 100)
                        : 0}%"
                    ></div>
                  </div>
                </div>
              {/if}
            </div>
            </div>
          {:else if activeTab === "storage"}
            <div class="space-y-4">
              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] divide-y divide-[var(--border)]">
                <div class="flex items-center justify-between px-3 py-2.5 text-xs">
                  <span class="text-[var(--muted)]">Library index</span>
                  <span class="tabular-nums">{formatBytes(storage?.tracks_bytes ?? 0)}</span>
                </div>
                <div class="flex items-center justify-between px-3 py-2.5 text-xs">
                  <span class="text-[var(--muted)]">Cached covers</span>
                  <span class="tabular-nums">
                    {storage?.covers_count ?? 0} files · {formatBytes(storage?.covers_bytes ?? 0)}
                  </span>
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                <div class="flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Clear cache</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      Removes the library index and extracted covers, then rescans. Playlists and
                      settings are kept.
                    </div>
                  </div>
                  {#if confirmClear}
                    <div class="flex items-center gap-1 shrink-0">
                      <button
                        onclick={performClearCache}
                        disabled={clearing}
                        class="px-2 py-1 rounded-md text-[11px] bg-red-500/20 text-red-400 hover:bg-red-500/30 transition disabled:opacity-50"
                      >
                        {clearing ? "Clearing…" : "Confirm"}
                      </button>
                      <button
                        onclick={() => (confirmClear = false)}
                        disabled={clearing}
                        class="px-2 py-1 rounded-md text-[11px] text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
                      >
                        Cancel
                      </button>
                    </div>
                  {:else}
                    <button
                      onclick={() => (confirmClear = true)}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-red-400 hover:border-red-400/50 transition shrink-0"
                    >
                      <Trash2 size={13} />
                      Clear cache
                    </button>
                  {/if}
                </div>
                {#if cacheMessage}
                  <div class="text-[11px] text-emerald-400 mt-2">{cacheMessage}</div>
                {/if}
                {#if cacheError}
                  <div class="text-[11px] text-red-400 mt-2 break-words">{cacheError}</div>
                {/if}
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-red-400/20 p-3">
                <div class="flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-xs text-[var(--text)]">Reset app data</div>
                    <div class="text-[11px] text-[var(--muted)] mt-0.5">
                      {#if confirmReset}
                        Deletes settings, playlists, playback session, and cache. Music and lyric
                        files are not touched. Lokal Music will close afterwards.
                      {:else}
                        Delete all settings, playlists, playback session, and cached library data.
                      {/if}
                    </div>
                  </div>
                  {#if confirmReset}
                    <div class="flex items-center gap-1 shrink-0">
                      <button
                        onclick={performResetData}
                        disabled={resetting}
                        class="px-2 py-1 rounded-md text-[11px] bg-red-500/20 text-red-400 hover:bg-red-500/30 transition disabled:opacity-50"
                      >
                        {resetting ? "Clearing…" : "Confirm"}
                      </button>
                      <button
                        onclick={() => (confirmReset = false)}
                        disabled={resetting}
                        class="px-2 py-1 rounded-md text-[11px] text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                      >
                        Cancel
                      </button>
                    </div>
                  {:else}
                    <button
                      onclick={() => {
                        confirmReset = true;
                        resetError = "";
                      }}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-red-400 hover:border-red-400/50 transition shrink-0"
                    >
                      <Trash2 size={13} />
                      Reset
                    </button>
                  {/if}
                </div>
                {#if resetMessage}
                  <div class="text-[11px] text-emerald-400 mt-2">{resetMessage}</div>
                {/if}
                {#if resetError}
                  <div class="text-[11px] text-red-400 mt-2 break-words">{resetError}</div>
                {/if}
              </div>

              <div class="flex items-start gap-2 text-[11px] text-[var(--muted)] rounded-lg border border-[var(--border)] p-3">
                <Info size={13} class="mt-0.5 shrink-0" />
                <div>
                  Caches live under{" "}
                  <code class="text-[var(--text)]">~/.cache/com.imbad.lokalmusic/</code> (tracks.json,
                  covers/). Settings live under{" "}
                  <code class="text-[var(--text)]">~/.config/com.imbad.lokalmusic/</code>, while
                  playlists and the playback session live under{" "}
                  <code class="text-[var(--text)]">~/.local/share/com.imbad.lokalmusic/</code>.
                  Lyrics are stored as .lrc files beside your audio files.
                </div>
              </div>
            </div>
          {:else if activeTab === "desktop"}
            <div class="space-y-4">
              {#if !installStatus}
                <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-4 text-xs text-[var(--muted)]">
                  Checking desktop integration…
                </div>
              {:else if !installStatus.supported}
                <div class="flex items-start gap-2 text-[11px] text-[var(--muted)] rounded-lg border border-[var(--border)] p-3">
                  <Info size={13} class="mt-0.5 shrink-0" />
                  <div>Installing Lokal Music on the desktop is only available on Linux.</div>
                </div>
              {:else}
                <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3">
                  <div class="flex items-start justify-between gap-3">
                    <div class="min-w-0">
                      <div class="flex items-center gap-2">
                        <div class="text-xs text-[var(--text)]">Install on this computer</div>
                        <span
                          class="px-1.5 py-0.5 rounded-full text-[10px] font-medium {installStatus.installed
                            ? 'bg-emerald-500/15 text-emerald-400'
                            : installStatus.has_artifacts
                              ? 'bg-amber-500/15 text-amber-400'
                              : 'bg-[var(--panel-hover)] text-[var(--muted)]'}"
                        >
                          {installStateLabel}
                        </span>
                      </div>
                      <div class="text-[11px] text-[var(--muted)] mt-0.5">
                        Copies Lokal Music to your local bin folder, adds an app menu entry, and installs
                        its icon so you can launch it like any other app.
                      </div>
                    </div>
                    <button
                      onclick={performInstall}
                      disabled={installBusy || installStatus.is_dev_build}
                      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-50 disabled:cursor-not-allowed shrink-0"
                    >
                      <Download size={13} />
                      {installBusy
                        ? "Working…"
                        : installStatus.installed
                          ? "Reinstall"
                          : installStatus.has_artifacts
                            ? "Repair"
                            : "Install"}
                    </button>
                  </div>

                  {#if installStatus.is_dev_build}
                    <div class="mt-3 rounded-md border border-amber-400/30 bg-amber-400/10 px-2.5 py-2 text-[11px] text-amber-300">
                      You're running a development build. Desktop install requires a release build:
                      run <code class="text-[var(--text)]">npm run tauri build</code> and install
                      from the built app.
                    </div>
                  {/if}

                  <div class="mt-3 rounded-md border border-[var(--border)] divide-y divide-[var(--border)] text-[11px]">
                    <div class="flex items-center justify-between gap-3 px-3 py-2">
                      <span class="text-[var(--muted)] shrink-0">Application</span>
                      <code class="text-[10px] text-[var(--text)] break-all text-right">
                        {installStatus.binary_path}
                      </code>
                    </div>
                    <div class="flex items-center justify-between gap-3 px-3 py-2">
                      <span class="text-[var(--muted)] shrink-0">Menu entry</span>
                      <code class="text-[10px] text-[var(--text)] break-all text-right">
                        {installStatus.desktop_entry_path}
                      </code>
                    </div>
                    <div class="flex items-center justify-between gap-3 px-3 py-2">
                      <span class="text-[var(--muted)] shrink-0">Icon</span>
                      <code class="text-[10px] text-[var(--text)] break-all text-right">
                        {installStatus.icon_path}
                      </code>
                    </div>
                  </div>
                </div>

                {#if installStatus.has_artifacts}
                  {#if confirmUninstall}
                    <div class="rounded-lg bg-[var(--bg)] border border-red-400/30 p-3">
                      <div class="text-xs text-[var(--text)]">Uninstall Lokal Music?</div>
                      <div class="text-[11px] text-[var(--muted)] mt-0.5">
                        This removes the installed app, the app menu entry, and its icons.
                      </div>
                      <label
                        class="mt-3 flex items-start gap-2 text-[11px] text-[var(--text)] cursor-pointer"
                      >
                        <input
                          type="checkbox"
                          bind:checked={removeDataOnUninstall}
                          disabled={installBusy}
                          class="mt-0.5 accent-[var(--accent)]"
                        />
                        <span>
                          Also delete app data
                          <span class="block text-[var(--muted)]">
                            Library cache, playlists, settings, and session state. Lokal Music will close
                            afterwards.
                          </span>
                        </span>
                      </label>
                      <div class="mt-3 flex items-center justify-end gap-1.5">
                        <button
                          onclick={() => (confirmUninstall = false)}
                          disabled={installBusy}
                          class="px-2.5 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
                        >
                          Cancel
                        </button>
                        <button
                          onclick={performUninstall}
                          disabled={installBusy}
                          class="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-red-500/20 text-red-400 hover:bg-red-500/30 transition disabled:opacity-50"
                        >
                          {installBusy ? "Uninstalling…" : "Uninstall"}
                        </button>
                      </div>
                    </div>
                  {:else}
                    <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 flex items-center justify-between gap-3">
                      <div class="min-w-0">
                        <div class="text-xs text-[var(--text)]">Uninstall from this computer</div>
                        <div class="text-[11px] text-[var(--muted)] mt-0.5">
                          Removes the installed app, app menu entry, and icons. Your music files are
                          never touched.
                        </div>
                      </div>
                      <button
                        onclick={() => {
                          confirmUninstall = true;
                          installError = "";
                          installMessage = "";
                        }}
                        class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-red-400 hover:border-red-400/50 transition shrink-0"
                      >
                        <Trash2 size={13} />
                        Uninstall
                      </button>
                    </div>
                  {/if}
                {/if}

                {#if installMessage}
                  <div class="text-[11px] text-emerald-400">{installMessage}</div>
                {/if}
                {#if installError}
                  <div class="text-[11px] text-red-400 break-words">{installError}</div>
                {/if}

                <div class="flex items-start gap-2 text-[11px] text-[var(--muted)] rounded-lg border border-[var(--border)] p-3">
                  <Info size={13} class="mt-0.5 shrink-0" />
                  <div>Installs for your current user only. No sudo required.</div>
                </div>
              {/if}
            </div>
          {:else if activeTab === "shortcuts"}
            <div class="rounded-lg border border-[var(--border)] overflow-hidden">
              {#each shortcuts as row, i}
                <div
                  class="flex items-center justify-between gap-4 px-3 py-2.5 text-xs {i > 0
                    ? 'border-t border-[var(--border)]'
                    : ''}"
                >
                  <span class="text-[var(--muted)]">{row.label}</span>
                  <span class="flex items-center gap-1 shrink-0">
                    {#each row.keys as key}
                      <kbd
                        class="px-1.5 py-0.5 rounded-md bg-[var(--bg)] border border-[var(--border)] text-[10px] text-[var(--text)] font-mono"
                      >
                        {key}
                      </kbd>
                    {/each}
                  </span>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </section>
    </div>
  </div>

  <FolderPicker
    open={folderPickerOpen}
    initial={musicDir}
    onSelect={selectFolder}
    onCancel={() => (folderPickerOpen = false)}
  />

  <ColorPicker
    open={accentPickerOpen}
    value={settingsState.accent}
    onPreview={previewAccent}
    onApply={applyAccentPicker}
    onCancel={cancelAccentPicker}
  />
{/if}
