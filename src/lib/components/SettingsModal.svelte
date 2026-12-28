<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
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
  import FolderPicker from "./FolderPicker.svelte";
  import Select from "./Select.svelte";
  import {
    settingsState,
    ACCENT_PRESETS,
    setTheme,
    setAccent,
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
      installMessage = "Lokal installed. You can launch it from your app menu.";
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
        ? "Uninstalled. Lokal will close now."
        : "Uninstalled. You can close Lokal now.";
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
    if (!open) wasOpen = false;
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
      window.dispatchEvent(new Event("lokal:output-changed"));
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
      resetMessage = "App data cleared. Lokal will close now.";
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
          <span>Lokal{version ? ` v${version}` : ""}</span>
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
                        if (e.key === "Enter") onApplyMusicDir();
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
                    class="px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition shrink-0"
                  >
                    Apply
                  </button>
                </div>
                <div class="text-[11px] text-[var(--muted)] mt-1.5">
                  Press Enter to apply and rescan the folder.
                </div>
              </div>

              <div class="rounded-lg bg-[var(--bg)] border border-[var(--border)] p-3 flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <div class="text-xs text-[var(--text)] tabular-nums">
                    {trackCount} tracks indexed
                  </div>
                  <div class="text-[11px] text-[var(--muted)] mt-0.5">
                    Rescan if files were added, removed, or retagged.
                  </div>
                </div>
                <button
                  onclick={onRescan}
                  disabled={searching}
                  class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 shrink-0"
                >
                  <RefreshCw size={13} class={searching ? "animate-spin" : ""} />
                  {searching ? "Scanning…" : "Rescan"}
                </button>
              </div>

              <div class="flex items-start gap-2 text-[11px] text-[var(--muted)] rounded-lg border border-[var(--border)] p-3">
                <Info size={13} class="mt-0.5 shrink-0" />
                <div>
                  Lokal reads embedded tags and cover art from audio files. Supported formats:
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
                  <label
                    class="w-8 h-8 rounded-full overflow-hidden border border-[var(--border)] cursor-pointer relative"
                    title="Custom color"
                    style="background: {settingsState.accent};"
                  >
                    <input
                      type="color"
                      value={settingsState.accent}
                      onchange={(e) => setAccent(e.currentTarget.value)}
                      class="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
                      aria-label="Custom accent color"
                    />
                  </label>
                </div>
                <div class="text-[11px] text-[var(--muted)] mt-2">
                  Pick a preset or choose any custom color. Changes apply instantly.
                </div>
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
                        files are not touched. Lokal will close afterwards.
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
                  <code class="text-[var(--text)]">~/.cache/com.imbad.lokal/</code> (tracks.json,
                  covers/). Settings live under{" "}
                  <code class="text-[var(--text)]">~/.config/com.imbad.lokal/</code>, while
                  playlists and the playback session live under{" "}
                  <code class="text-[var(--text)]">~/.local/share/com.imbad.lokal/</code>.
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
                  <div>Installing Lokal on the desktop is only available on Linux.</div>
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
                        Copies Lokal to your local bin folder, adds an app menu entry, and installs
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
                      <div class="text-xs text-[var(--text)]">Uninstall Lokal?</div>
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
                            Library cache, playlists, settings, and session state. Lokal will close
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
{/if}
