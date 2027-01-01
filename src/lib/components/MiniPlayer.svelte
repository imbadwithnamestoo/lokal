<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Maximize2 from "lucide-svelte/icons/maximize-2";
  import X from "lucide-svelte/icons/x";
  import SkipBack from "lucide-svelte/icons/skip-back";
  import SkipForward from "lucide-svelte/icons/skip-forward";
  import Play from "lucide-svelte/icons/play";
  import Pause from "lucide-svelte/icons/pause";
  import type { Track } from "../types";
  import { formatDuration } from "../mock";
  import {
    playerState,
    togglePlay,
    playNextQueueItem,
    playPrevQueueItem,
    getPlaybackPosition,
    markSeekPending,
  } from "../player.svelte";
  import { notifyError } from "../toast.svelte";
  import { exitMiniMode } from "../windowMode.svelte";
  import Visualizer from "./Visualizer.svelte";

  let {
    coverUrl,
  }: {
    coverUrl: (t: Track | null) => string | null;
  } = $props();

  let progress = $state(0);
  let dragging = $state(false);
  let lastPath: string | null | undefined = undefined;

  let track = $derived(playerState.selected);
  let playing = $derived(playerState.playing);
  let progressPct = $derived(
    track && track.duration_secs > 0
      ? Math.min(100, Math.max(0, (progress / track.duration_secs) * 100))
      : 0
  );

  onMount(() => {
    progress = getPlaybackPosition();
    const timer = window.setInterval(() => {
      if (!dragging) progress = getPlaybackPosition();
    }, 150);
    const onExternalSeek = (e: Event) => {
      const target = Number((e as CustomEvent<number>).detail);
      if (Number.isFinite(target)) progress = target;
    };
    window.addEventListener("lokalmusic:seek", onExternalSeek);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("lokalmusic:seek", onExternalSeek);
    };
  });

  $effect(() => {
    const path = track?.path ?? null;
    if (lastPath === undefined) {
      lastPath = path;
      progress = getPlaybackPosition();
      return;
    }
    if (path !== lastPath) {
      lastPath = path;
      progress = 0;
    }
  });

  async function handleToggle() {
    if (!playerState.selected) return;
    if (progress <= 0.01 && !playerState.playing) {
      try {
        await invoke("play_track", { path: playerState.selected.path });
        playerState.playing = true;
      } catch (e) {
        notifyError("Playback control failed", e);
      }
      return;
    }
    await togglePlay();
  }

  function handleSeek(e: Event) {
    if (!track) return;
    const secs = Math.floor(Number((e.currentTarget as HTMLInputElement).value));
    progress = secs;
    dragging = false;
    markSeekPending(450);
    window.dispatchEvent(new CustomEvent("lokalmusic:seek", { detail: secs }));
    invoke("seek_audio", { secs }).catch(() => {});
  }

  function closeWindow() {
    getCurrentWindow().close().catch(() => {});
  }
</script>

<div
  class="fixed inset-0 flex flex-col bg-[var(--panel)] text-[var(--text)] overflow-hidden border border-[var(--border)]"
  data-tauri-drag-region
>
  <div class="flex-1 min-h-0 flex items-center gap-3 pl-3 pr-2 pt-3 pb-1">
    <div
      class="w-20 h-20 rounded-xl overflow-hidden bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] flex items-center justify-center shrink-0 pointer-events-none"
      data-tauri-drag-region
    >
      {#if coverUrl(track)}
        <img src={coverUrl(track)} alt="" class="w-full h-full object-cover" draggable="false" />
      {:else}
        <span class="text-2xl opacity-30">♪</span>
      {/if}
    </div>

    <div class="flex-1 min-w-0 self-stretch flex flex-col justify-center gap-2">
      <div class="flex items-center gap-1 min-w-0">
        <div class="flex-1 min-w-0" data-tauri-drag-region>
          <div class="text-[13px] font-semibold truncate leading-tight" data-tauri-drag-region>
            {track?.title ?? "No track selected"}
          </div>
          <div class="text-[11px] text-[var(--muted)] truncate mt-0.5" data-tauri-drag-region>
            {track?.artist ?? "—"}
          </div>
        </div>
        <button
          type="button"
          onclick={() => exitMiniMode()}
          class="w-6 h-6 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition shrink-0"
          title="Exit mini player (Esc)"
          aria-label="Exit mini player"
        >
          <Maximize2 size={12} />
        </button>
        <button
          type="button"
          onclick={closeWindow}
          class="w-6 h-6 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition shrink-0"
          title="Close"
          aria-label="Close"
        >
          <X size={13} />
        </button>
      </div>

      <div class="flex items-center gap-2 min-w-0">
        <button
          type="button"
          disabled={!track}
          onclick={() => playPrevQueueItem()}
          class="w-6 h-6 flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30 shrink-0"
          title="Previous"
          aria-label="Previous"
        >
          <SkipBack size={15} />
        </button>
        <button
          type="button"
          disabled={!track}
          onclick={handleToggle}
          class="w-8 h-8 rounded-full bg-[var(--accent)] text-white flex items-center justify-center hover:brightness-110 transition disabled:opacity-30 shrink-0"
          title={playing ? "Pause" : "Play"}
          aria-label={playing ? "Pause" : "Play"}
        >
          {#if playing}
            <Pause size={14} fill="currentColor" />
          {:else}
            <Play size={14} fill="currentColor" class="ml-0.5" />
          {/if}
        </button>
        <button
          type="button"
          disabled={!track}
          onclick={() => playNextQueueItem()}
          class="w-6 h-6 flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30 shrink-0"
          title="Next"
          aria-label="Next"
        >
          <SkipForward size={15} />
        </button>
        <Visualizer playing={playing && !!track} bands={20} class="w-28 h-7 ml-auto shrink-0" />
      </div>
    </div>
  </div>

  <div class="h-7 px-3 pb-1 flex items-center gap-2 text-[10px] text-[var(--muted)] shrink-0">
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
      class="flex-1 min-w-0 disabled:opacity-30"
      aria-label="Seek"
    />
    <span class="w-9 tabular-nums">{formatDuration(track?.duration_secs ?? 0)}</span>
  </div>
</div>
