<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { settingsState } from "../settings.svelte";
  import { notifyError } from "../toast.svelte";
  import { onMount } from "svelte";
  import type { Track } from "../types";
  import { albumArtistOf } from "../library.svelte";
  import { formatDuration } from "../mock";
  import {
    clearSeekPending,
    isSeekPending,
    markSeekPending,
    playerState,
    setPlaybackPosition,
  } from "../player.svelte";
  import Shuffle from "lucide-svelte/icons/shuffle";
  import SkipBack from "lucide-svelte/icons/skip-back";
  import Play from "lucide-svelte/icons/play";
  import Pause from "lucide-svelte/icons/pause";
  import SkipForward from "lucide-svelte/icons/skip-forward";
  import Repeat from "lucide-svelte/icons/repeat";
  import Repeat1 from "lucide-svelte/icons/repeat-1";
  import Square from "lucide-svelte/icons/square";
  import Volume2 from "lucide-svelte/icons/volume-2";
  import Volume1 from "lucide-svelte/icons/volume-1";
  import VolumeX from "lucide-svelte/icons/volume-x";
  import ListMusic from "lucide-svelte/icons/list-music";
  import FileText from "lucide-svelte/icons/file-text";
  import Minimize2 from "lucide-svelte/icons/minimize-2";
  import { enterMiniMode } from "../windowMode.svelte";
  import SleepTimer from "./SleepTimer.svelte";
  import { shouldHoldPlaybackForSleepTimer } from "../sleepTimer.svelte";

  let {
    track,
    coverUrl,
    nextTrack = null,
    playing = $bindable(false),
    queueOpen = $bindable(false),
    showLyrics = $bindable(false),
    shuffle = $bindable(false),
    repeat = $bindable<"off" | "all" | "one">("off"),
    onToggleShuffle,
    onPrev,
    onNext,
    onAdvanceGapless,
    onAdvancePlay,
    onGoToAlbum,
    onGoToArtist,
  }: {
    track: Track | null;
    coverUrl: string | null;
    nextTrack?: Track | null;
    playing?: boolean;
    queueOpen?: boolean;
    showLyrics?: boolean;
    shuffle?: boolean;
    repeat?: "off" | "all" | "one";
    onToggleShuffle?: () => void;
    onPrev?: () => void;
    onNext?: () => void;
    onAdvanceGapless?: (track: Track) => void;
    onAdvancePlay?: (track: Track) => void;
    onGoToAlbum?: (t: Track) => void;
    onGoToArtist?: (t: Track) => void;
  } = $props();

  // Distribute the slider's travel evenly in decibels instead of linear
  // amplitude, so loudness changes feel consistent across the whole range.
  const VOLUME_RANGE_DB = 40;

  function sliderToVolume(position: number): number {
    const x = Math.min(100, Math.max(0, position)) / 100;
    if (x <= 0) return 0;
    return Math.pow(10, (VOLUME_RANGE_DB * (x - 1)) / 20);
  }

  function volumeToSlider(amplitude: number): number {
    const clamped = Math.min(1, Math.max(0, amplitude));
    if (!Number.isFinite(clamped) || clamped <= 0) return 0;
    const db = 20 * Math.log10(clamped);
    return Math.min(100, Math.max(0, (1 + db / VOLUME_RANGE_DB) * 100));
  }

  let progress = $state(0);
  let volume = $state(75);
  let lastVolume = 75;
  let volumeReady = $state(false);
  let dragging = $state(false);
  let switching = false;
  let preloadArmedPath = $state<string | null>(null);
  let preloadedTargetPath = $state<string | null>(null);
  let crossfadeArmedPath = $state<string | null>(null);
  let currentTrackPath = $state<string | null>(null);
  let navSeq = $state(0);

  let muted = $derived(volume === 0);
  let VolumeIcon = $derived(volume === 0 ? VolumeX : volume < 50 ? Volume1 : Volume2);
  let progressPct = $derived(
    track && track.duration_secs > 0
      ? Math.min(100, Math.max(0, (progress / track.duration_secs) * 100))
      : 0
  );
  let volumePct = $derived(Math.min(100, Math.max(0, volume)));

  onMount(() => {
    let disposed = false;
    let unlistenVolume: (() => void) | null = null;

    const onOutputChanged = () => {
      preloadArmedPath = null;
      preloadedTargetPath = null;
      crossfadeArmedPath = null;
      invoke("discard_preload").catch(() => {});
    };
    window.addEventListener("lokalmusic:output-changed", onOutputChanged);

    const onPointerUp = () => {
      if (dragging) dragging = false;
    };
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerUp);

    const onExternalSeek = (e: Event) => {
      const target = Number((e as CustomEvent<number>).detail);
      if (!Number.isFinite(target)) return;
      progress = target;
      preloadArmedPath = null;
      preloadedTargetPath = null;
      crossfadeArmedPath = null;
    };
    window.addEventListener("lokalmusic:seek", onExternalSeek);

    const onSleepEnded = () => {
      progress = 0;
      navSeq += 1;
      preloadArmedPath = null;
      preloadedTargetPath = null;
      crossfadeArmedPath = null;
      clearSeekPending();
    };
    window.addEventListener("lokalmusic:sleep-ended", onSleepEnded);

    listen<number>("mpris:volume", (e) => {
      const amplitude = Number(e.payload);
      if (!Number.isFinite(amplitude)) return;
      const pct = Math.round(volumeToSlider(amplitude));
      volume = pct;
      if (pct > 0) lastVolume = pct;
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else unlistenVolume = unlisten;
      })
      .catch(() => {});

    (async () => {
      try {
        const saved = await invoke<number>("get_volume");
        if (typeof saved === "number" && Number.isFinite(saved) && saved >= 0 && saved <= 1) {
          const pct = Math.round(volumeToSlider(saved));
          volume = pct;
          if (pct > 0) lastVolume = pct;
        }
      } catch {}
      volumeReady = true;
    })();

    return () => {
      disposed = true;
      window.removeEventListener("lokalmusic:output-changed", onOutputChanged);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerUp);
      window.removeEventListener("lokalmusic:seek", onExternalSeek);
      window.removeEventListener("lokalmusic:sleep-ended", onSleepEnded);
      unlistenVolume?.();
    };
  });

  $effect(() => {
    const path = track?.path ?? null;
    if (path !== currentTrackPath) {
      currentTrackPath = path;
      const restored =
        path !== null &&
        playerState.restorePath === path &&
        playerState.restorePosition !== null;
      progress = restored ? (playerState.restorePosition ?? 0) : 0;
      if (restored) {
        playerState.restorePath = null;
        playerState.restorePosition = null;
      }
      preloadArmedPath = null;
      preloadedTargetPath = null;
      crossfadeArmedPath = null;
      clearSeekPending();
      navSeq += 1;
    }
  });

  $effect(() => {
    setPlaybackPosition(progress);
  });

  $effect(() => {
    shuffle;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    invoke("discard_preload").catch(() => {});
  });

  $effect(() => {
    if (settingsState.gapless && !settingsState.crossfade) return;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    invoke("discard_preload").catch(() => {});
  });

  $effect(() => {
    // Toggling crossfade changes how the next track is handed over.
    settingsState.crossfade;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    invoke("discard_preload").catch(() => {});
  });

  $effect(() => {
    const t = track;
    if (!t) return;
    invoke("set_current_duration", { forPath: t.path, secs: t.duration_secs }).catch(() => {});
  });

  $effect(() => {
    if (!volumeReady) return;
    invoke("set_volume", { volume: sliderToVolume(volume) }).catch(() => {});
  });

  $effect(() => {
    if (!playing || !track) return;
    const interval = setInterval(async () => {
      if (dragging || switching) return;
      // During the sleep-timer fade-out, hold track transitions so the fade
      // finishes cleanly and nothing advances into the next track.
      if (shouldHoldPlaybackForSleepTimer()) return;
      const t = track;
      if (!t) return;
      const seqAtStart = navSeq;
      const stillValid = () =>
        navSeq === seqAtStart && track?.path === t.path && !dragging;
      try {
        const boundary = await invoke<boolean>("is_boundary_passed", { forPath: t.path });
        if (!stillValid()) return;
        if (boundary) {
          switching = true;
          const expected = nextTrack;
          const preloaded = preloadedTargetPath;
          if (expected && preloaded === expected.path && settingsState.gapless) {
            await invoke("promote_preloaded", { forPath: t.path }).catch(() => {});
            if (navSeq !== seqAtStart || track?.path !== t.path) {
              switching = false;
              return;
            }
            preloadArmedPath = null;
            preloadedTargetPath = null;
            onAdvanceGapless?.(expected);
          } else if (expected) {
            await invoke("discard_preload").catch(() => {});
            if (navSeq !== seqAtStart || track?.path !== t.path) {
              switching = false;
              return;
            }
            preloadArmedPath = null;
            preloadedTargetPath = null;
            onAdvancePlay?.(expected);
          } else {
            await invoke("discard_preload").catch(() => {});
            playing = false;
          }
          setTimeout(() => (switching = false), 250);
          return;
        }

        if (isSeekPending()) return;

        const pos = await invoke<number>("get_position");
        if (!stillValid()) return;
        if (isSeekPending()) return;
        progress = pos;

        const remaining = (t.duration_secs ?? 0) - pos;
        if (
          settingsState.crossfade &&
          repeat !== "one" &&
          nextTrack &&
          nextTrack.path !== t.path &&
          crossfadeArmedPath !== t.path
        ) {
          const fadeSecs = Math.min(
            settingsState.crossfadeSecs,
            Math.max(0.5, t.duration_secs / 2)
          );
          if (remaining <= fadeSecs && remaining > -1.5) {
            crossfadeArmedPath = t.path;
            const expected = nextTrack;
            try {
              await invoke("start_crossfade", {
                nextPath: expected.path,
                durationSecs: expected.duration_secs,
                fadeSecs,
                forPath: t.path,
              });
              if (navSeq !== seqAtStart || track?.path !== t.path) return;
              switching = true;
              preloadArmedPath = null;
              preloadedTargetPath = null;
              progress = 0;
              onAdvanceGapless?.(expected);
              setTimeout(() => (switching = false), 250);
              return;
            } catch {
              crossfadeArmedPath = null;
            }
          }
        }

        if (
          settingsState.gapless &&
          !settingsState.crossfade &&
          preloadArmedPath !== t.path &&
          nextTrack &&
          nextTrack.path !== t.path &&
          remaining <= 4 &&
          remaining > 0
        ) {
          preloadArmedPath = t.path;
          preloadedTargetPath = nextTrack.path;
          invoke("preload_next", {
            path: nextTrack.path,
            durationSecs: nextTrack.duration_secs,
            forPath: t.path,
          }).catch(() => {});
        }

        const done = await invoke<boolean>("is_finished");
        if (!stillValid()) return;
        if (done && playing) {
          switching = true;
          if (repeat === "one") {
            await invoke("seek_audio", { secs: 0 });
            await invoke("play_track", { path: t.path });
            playing = true;
          } else if (onNext) {
            onNext();
          } else {
            playing = false;
          }
          setTimeout(() => (switching = false), 300);
        }
      } catch {}
    }, 100);
    return () => clearInterval(interval);
  });

  async function togglePlay() {
    if (!track) return;
    navSeq += 1;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    try {
      if (progress === 0) {
        await invoke("play_track", { path: track.path });
        await invoke("set_volume", { volume: sliderToVolume(volume) });
        playing = true;
      } else {
        const paused = await invoke<boolean>("toggle_pause");
        playing = !paused;
      }
    } catch (e) {
      notifyError(`Couldn't play "${track.title}"`, e);
      playing = false;
    }
  }

  function handleSeek(e: Event) {
    if (!track) return;
    const secs = Math.floor(Number((e.currentTarget as HTMLInputElement).value));
    progress = secs;
    dragging = false;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    navSeq += 1;
    markSeekPending(450);
    invoke("seek_audio", { secs });
  }

  function cycleRepeat() {
    repeat = repeat === "off" ? "all" : repeat === "all" ? "one" : "off";
  }

  function toggleMute() {
    if (volume === 0) {
      volume = lastVolume || 75;
    } else {
      lastVolume = volume;
      volume = 0;
    }
  }

  function handleVolumeInput(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    volume = v;
    if (v > 0) lastVolume = v;
  }

  function toggleLyrics() {
    if (!showLyrics) {
      queueOpen = false;
      showLyrics = true;
    } else {
      showLyrics = false;
    }
  }

  function toggleQueue() {
    if (!queueOpen) {
      showLyrics = false;
    }
    queueOpen = !queueOpen;
  }

  function doPrev() {
    navSeq += 1;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    onPrev?.();
  }

  function doNext() {
    navSeq += 1;
    preloadArmedPath = null;
    preloadedTargetPath = null;
    crossfadeArmedPath = null;
    onNext?.();
  }
</script>

<footer class="h-20 bg-[var(--panel)] border-t border-[var(--border)] px-4 grid grid-cols-[1fr_2fr_1fr] items-center gap-4 shrink-0">
  <div class="flex items-center gap-3 min-w-0">
    <div class="w-12 h-12 rounded-lg bg-gradient-to-br from-zinc-700 to-zinc-900 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
      {#if coverUrl}
        <img src={coverUrl} alt="" class="w-full h-full object-cover" />
      {:else}
        <span class="text-lg opacity-40">♪</span>
      {/if}
    </div>
    <div class="min-w-0">
      {#if track}
        <button
          onclick={() => onGoToAlbum?.(track)}
          class="block text-sm font-medium truncate max-w-full hover:text-[var(--accent)] transition text-left"
          title={track.album}
        >
          {track.title}
        </button>
        <button
          onclick={() => onGoToArtist?.(track)}
          class="block text-xs text-[var(--muted)] truncate max-w-full hover:text-[var(--text)] transition text-left"
          title={albumArtistOf(track)}
        >
          {albumArtistOf(track)}
        </button>
      {:else}
        <div class="text-sm font-medium truncate">No track selected</div>
        <div class="text-xs text-[var(--muted)] truncate">—</div>
      {/if}
    </div>
  </div>

  <div class="flex flex-col items-center gap-1.5 w-full max-w-xl mx-auto">
    <div class="flex items-center gap-4">
      <button
        disabled={!track}
        onclick={() => onToggleShuffle?.()}
        class="transition disabled:opacity-30 {shuffle
          ? 'text-[var(--accent)]'
          : 'text-[var(--muted)] hover:text-[var(--text)]'}"
        title="Shuffle"
      >
        <Shuffle size={15} />
      </button>
      <button
        disabled={!track}
        onclick={() => {
          navSeq += 1;
          preloadArmedPath = null;
          preloadedTargetPath = null;
          crossfadeArmedPath = null;
          invoke("stop_audio").then(() => {
            playing = false;
            progress = 0;
          });
        }}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Stop"
      >
        <Square size={14} />
      </button>
      <button
        disabled={!track}
        onclick={doPrev}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Previous"
      >
        <SkipBack size={17} />
      </button>
      <button
        disabled={!track}
        onclick={togglePlay}
        class="w-9 h-9 rounded-full bg-[var(--accent)] text-white flex items-center justify-center hover:brightness-110 transition disabled:opacity-30"
      >
        {#if playing}
          <Pause size={16} fill="currentColor" />
        {:else}
          <Play size={16} fill="currentColor" class="ml-0.5" />
        {/if}
      </button>
      <button
        disabled={!track}
        onclick={doNext}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Next"
      >
        <SkipForward size={17} />
      </button>
      <button
        disabled={!track}
        onclick={cycleRepeat}
        class="transition disabled:opacity-30 {repeat !== 'off'
          ? 'text-[var(--accent)]'
          : 'text-[var(--muted)] hover:text-[var(--text)]'}"
        title="Repeat: {repeat}"
      >
        {#if repeat === "one"}
          <Repeat1 size={15} />
        {:else}
          <Repeat size={15} />
        {/if}
      </button>
    </div>

    <div class="w-full flex items-center gap-2 text-[11px] text-[var(--muted)]">
      <span class="w-9 text-right tabular-nums">{formatDuration(Math.floor(progress))}</span>
      <input
        type="range"
        min="0"
        max={Math.max(track?.duration_secs ?? 1, 1)}
        step="0.1"
        value={progress}
        disabled={!track}
        data-seek-slider="true"
        style="--pct: {progressPct}%"
        onmousedown={() => (dragging = true)}
        oninput={(e) => {
          dragging = true;
          progress = Number((e.currentTarget as HTMLInputElement).value);
        }}
        onchange={handleSeek}
        class="flex-1 disabled:opacity-30"
      />
      <span class="w-9 tabular-nums">{formatDuration(track?.duration_secs ?? 0)}</span>
    </div>
  </div>

  <div class="flex items-center gap-3 justify-end">
    <button
      onclick={() => enterMiniMode()}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs border bg-[var(--bg)] border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)] transition"
      title="Mini player (M)"
      aria-label="Mini player"
    >
      <Minimize2 size={14} />
    </button>
    <button
      onclick={toggleLyrics}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs border transition {showLyrics
        ? 'bg-[var(--accent)]/20 border-[var(--accent)] text-[var(--accent)]'
        : 'bg-[var(--bg)] border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
      title="Lyrics"
    >
      <FileText size={14} />
    </button>
    <SleepTimer />
    <button
      onclick={toggleQueue}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs border transition {queueOpen
        ? 'bg-[var(--accent)]/20 border-[var(--accent)] text-[var(--accent)]'
        : 'bg-[var(--bg)] border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
    >
      <ListMusic size={14} />
      Queue
    </button>
    <button
      onclick={toggleMute}
      class="text-[var(--muted)] hover:text-[var(--text)] transition shrink-0"
      title={muted ? "Unmute" : "Mute"}
    >
      <VolumeIcon size={15} />
    </button>
    <input
      type="range"
      min="0"
      max="100"
      value={volume}
      style="--pct: {volumePct}%"
      oninput={handleVolumeInput}
      class="w-20"
    />
  </div>
</footer>