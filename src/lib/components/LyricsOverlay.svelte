<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Track } from "../types";
  import { parseLyrics, findActiveIndex, type LyricLine } from "../lyrics";
  import { formatDuration } from "../mock";
  import {
    playerState,
    togglePlay,
    playPrevQueueItem,
    playNextQueueItem,
  } from "../player.svelte";
  import { notifyError } from "../toast.svelte";
  import { settingsState } from "../settings.svelte";
  import { getCoverPalette, type CoverPalette } from "../coverPalette";
  import { onMount } from "svelte";
  import { fade, fly } from "svelte/transition";
  import X from "lucide-svelte/icons/x";
  import SkipBack from "lucide-svelte/icons/skip-back";
  import SkipForward from "lucide-svelte/icons/skip-forward";
  import Play from "lucide-svelte/icons/play";
  import Pause from "lucide-svelte/icons/pause";
  import Visualizer from "./Visualizer.svelte";

  let {
    track,
    coverUrl,
    onClose,
  }: {
    track: Track | null;
    coverUrl: (t: Track | null) => string | null;
    onClose: () => void;
  } = $props();

  let lines = $state<LyricLine[]>([]);
  let lyricsSynced = $state(false);
  let loaded = $state(false);
  let listEl: HTMLDivElement | undefined = $state();
  let closeEl: HTMLButtonElement | undefined = $state();
  let progress = $state(0);
  let dragging = $state(false);
  let fetching = $state(false);
  let fetchError = $state(false);
  let followPausedUntil = 0;

  let coverPalette = $state<CoverPalette | null>(null);
  const fallbackAuraColors: [string, string, string] = [
    "#52525b",
    "#3f3f46",
    "#27272a",
  ];
  let auraColors = $derived<[string, string, string]>(
    coverPalette ?? fallbackAuraColors
  );

  let showLoading = $state(false);

  // When crossfade is enabled, match the visual crossfade to the audio blend.
  let crossfadeMs = $derived(
    settingsState.crossfade
      ? Math.round(settingsState.crossfadeSecs * 1000)
      : 0
  );
  let coverFadeMs = $derived(crossfadeMs || 500);
  // Text swaps stay short and sequential regardless of the audio crossfade so
  // two tracks' text is never readable at the same time.
  const TEXT_OUT_MS = 160;
  const TEXT_IN_DELAY_MS = 180;
  const TEXT_IN_MS = 320;
  const LYRICS_OUT_MS = 180;
  const LYRICS_IN_DELAY_MS = 200;
  const LYRICS_IN_MS = 320;

  $effect(() => {
    const coverPath = track?.cover_path ?? null;
    let cancelled = false;
    if (!coverPath) {
      coverPalette = null;
      return;
    }
    // Keep the previous palette visible until the next one resolves so the
    // background glides between album colors instead of flashing.
    getCoverPalette(coverPath)
      .then((palette) => {
        if (!cancelled) coverPalette = palette;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  });

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    closeEl?.focus();
    const onLyricsReady = (e: Event) => {
      const detail = (e as CustomEvent<{ path: string; raw: string }>).detail;
      if (!detail || detail.path !== track?.path) return;
      const parsed = parseLyrics(detail.raw);
      lines = parsed.lines;
      lyricsSynced = parsed.synced;
      loaded = true;
      fetchError = false;
    };
    window.addEventListener("lokalmusic:lyrics-ready", onLyricsReady);
    return () => {
      window.removeEventListener("lokalmusic:lyrics-ready", onLyricsReady);
      previous?.focus?.();
    };
  });

  let activeIndex = $derived(loaded ? findActiveIndex(lines, progress) : -1);
  let progressPct = $derived(
    track && track.duration_secs > 0
      ? Math.min(100, Math.max(0, (progress / track.duration_secs) * 100))
      : 0
  );
  let paused = $derived(!playerState.playing);

  $effect(() => {
    const t = track;
    let cancelled = false;
    if (!t) {
      lines = [];
      lyricsSynced = false;
      loaded = false;
      progress = 0;
      fetching = false;
      fetchError = false;
      return;
    }
    lines = [];
    lyricsSynced = false;
    loaded = false;
    showLoading = false;
    progress = 0;
    fetching = false;
    fetchError = false;
    const loadingTimer = setTimeout(() => {
      if (!cancelled) showLoading = true;
    }, 180);
    invoke<string | null>("load_lyrics", { path: t.path })
      .then((raw) => {
        if (cancelled) return;
        const parsed = raw ? parseLyrics(raw) : { synced: false, lines: [] };
        lines = parsed.lines;
        lyricsSynced = parsed.synced;
      })
      .catch(() => {
        if (cancelled) return;
        lines = [];
        lyricsSynced = false;
      })
      .finally(() => {
        if (!cancelled) loaded = true;
      });
    return () => {
      cancelled = true;
      clearTimeout(loadingTimer);
    };
  });

  async function fetchLyrics() {
    if (!track || fetching) return;
    const path = track.path;
    fetching = true;
    fetchError = false;
    try {
      const raw = await invoke<string | null>("fetch_lyrics", {
        path,
        artist: track.artist,
        title: track.title,
        album: track.album,
        durationSecs: track.duration_secs,
      });
      if (track?.path !== path) return;
      const parsed = raw ? parseLyrics(raw) : { synced: false, lines: [] };
      lines = parsed.lines;
      lyricsSynced = parsed.synced;
      loaded = true;
      if (!raw) fetchError = true;
      if (raw) {
        window.dispatchEvent(
          new CustomEvent("lokalmusic:lyrics-ready", { detail: { path, raw } })
        );
      }
    } catch (e) {
      if (track?.path !== path) return;
      fetchError = true;
      notifyError("Lyrics lookup failed", e);
    } finally {
      if (track?.path === path) fetching = false;
    }
  }

  $effect(() => {
    const path = track?.path ?? null;
    if (!path) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const pos = await invoke<number>("get_position");
        if (!cancelled && !dragging) progress = pos;
      } catch {}
    };
    poll();
    const interval = setInterval(poll, 100);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  });

  $effect(() => {
    const idx = activeIndex;
    if (!loaded || !lyricsSynced || idx < 0 || !listEl) return;
    if (Date.now() < followPausedUntil) return;
    const el = listEl.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    if (!el) return;
    const listRect = listEl.getBoundingClientRect();
    const elRect = el.getBoundingClientRect();
    const targetTop =
      elRect.top - listRect.top + listEl.scrollTop - (listRect.height - elRect.height) / 2;
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    listEl.scrollTo({ top: Math.max(0, targetTop), behavior: reduceMotion ? "auto" : "smooth" });
  });

  $effect(() => {
    const el = listEl;
    if (!el) return;
    const pauseFollow = () => {
      followPausedUntil = Date.now() + 4000;
    };
    const onPointerDown = (e: PointerEvent) => {
      const rect = el.getBoundingClientRect();
      if (e.clientX > rect.left + el.clientWidth) pauseFollow();
    };
    el.addEventListener("wheel", pauseFollow, { passive: true });
    el.addEventListener("touchmove", pauseFollow, { passive: true });
    el.addEventListener("pointerdown", onPointerDown);
    return () => {
      el.removeEventListener("wheel", pauseFollow);
      el.removeEventListener("touchmove", pauseFollow);
      el.removeEventListener("pointerdown", onPointerDown);
    };
  });

  function seekToLine(line: LyricLine) {
    if (!lyricsSynced || !Number.isFinite(line.time)) return;
    const secs = Math.max(0, Math.floor(line.time));
    invoke("seek_audio", { secs }).catch(() => {});
  }

  function handleSeek(e: Event) {
    if (!track) return;
    const secs = Math.floor(Number((e.currentTarget as HTMLInputElement).value));
    progress = secs;
    dragging = false;
    invoke("seek_audio", { secs }).catch(() => {});
  }
</script>

<div
  class="theater-root bg-[var(--bg)] overflow-hidden"
  style="position: fixed; top: 0; left: 0; right: 0; bottom: 0; width: 100vw; height: 100vh; z-index: 9999; --theater-fade: {coverFadeMs}ms;"
  role="dialog"
  aria-modal="true"
  aria-label="Lyrics theater"
>
  <div class="aura" aria-hidden="true">
    <div class="aura-blob aura-a" style="background: {auraColors[0]};"></div>
    <div class="aura-blob aura-b" style="background: {auraColors[1]};"></div>
    <div class="aura-blob aura-c" style="background: {auraColors[2]};"></div>
  </div>
  <div class="absolute inset-0 bg-[var(--bg)]/55 pointer-events-none"></div>
  <div class="theater-vignette absolute inset-0 pointer-events-none" aria-hidden="true"></div>

  <div class="absolute top-0 left-0 right-0 h-16 px-8 flex items-center justify-between z-10">
    <div class="text-[11px] uppercase tracking-wider text-[var(--muted)]">Theater</div>
    <button
      bind:this={closeEl}
      onclick={onClose}
      class="w-9 h-9 rounded-lg flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)] transition shrink-0"
      title="Exit theater mode (Esc)"
      aria-label="Exit theater mode"
    >
      <X size={18} />
    </button>
  </div>

  {#if !track}
    <div class="absolute left-0 right-0 top-16 bottom-0 flex items-center justify-center text-[var(--muted)]">
      Nothing playing
    </div>
  {:else}
    <div class="absolute left-0 right-0 top-16 bottom-0 flex">
      <div class="w-1/2 h-full min-h-0 overflow-y-auto px-8">
        <div class="min-h-full flex flex-col items-center justify-center py-6">
          <div class="cover-wrap {paused ? 'cover-paused' : 'cover-playing'}">
            <div class="cover-shell relative w-80 h-80 max-w-full max-h-[45vh] rounded-2xl overflow-hidden border border-[var(--border)] bg-gradient-to-br from-zinc-800 to-zinc-950 flex items-center justify-center">
              {#key track.path}
                {#if coverUrl(track)}
                  <img
                    src={coverUrl(track)}
                    alt={track.album}
                    class="cover-art"
                    in:fade={{ duration: coverFadeMs }}
                    out:fade={{ duration: coverFadeMs }}
                  />
                {:else}
                  <span
                    class="absolute inset-0 flex items-center justify-center text-6xl opacity-30"
                    in:fade={{ duration: coverFadeMs }}
                    out:fade={{ duration: coverFadeMs }}
                  >♪</span>
                {/if}
              {/key}
            </div>
          </div>

        <div class="relative mt-6 max-w-md w-full min-w-0 shrink-0 h-[3.25rem]">
          {#key track.path}
            <div
              class="absolute inset-0 text-center"
              in:fly={{ y: 8, duration: TEXT_IN_MS, delay: TEXT_IN_DELAY_MS }}
              out:fade={{ duration: TEXT_OUT_MS }}
            >
              <div class="text-xl font-semibold truncate">{track.title}</div>
              <div class="text-sm text-[var(--muted)] truncate mt-0.5">{track.artist}</div>
            </div>
          {/key}
        </div>

        <Visualizer
          playing={playerState.playing}
          bands={56}
          class="w-72 max-w-full h-14 mt-4 shrink-0"
          color="#ffffff"
        />

        <div class="w-full max-w-md mt-5 flex items-center gap-3 text-[11px] text-[var(--muted)] shrink-0">
          <span class="w-9 text-right tabular-nums">{formatDuration(Math.floor(progress))}</span>
          <input
            type="range"
            min="0"
            max={Math.max(track.duration_secs, 1)}
            step="0.1"
            value={progress}
            data-seek-slider="true"
            aria-label="Seek"
            style="--pct: {progressPct}%"
            onmousedown={() => (dragging = true)}
            oninput={(e) => {
              dragging = true;
              progress = Number((e.currentTarget as HTMLInputElement).value);
            }}
            onchange={handleSeek}
            class="flex-1"
          />
          <span class="w-9 tabular-nums">{formatDuration(track.duration_secs)}</span>
        </div>

        <div class="mt-5 flex items-center gap-6 shrink-0">
          <button
            onclick={() => playPrevQueueItem()}
            class="text-[var(--muted)] hover:text-[var(--text)] transition"
            title="Previous (Ctrl+←)"
          >
            <SkipBack size={24} />
          </button>
          <button
            onclick={() => togglePlay()}
            class="w-14 h-14 rounded-full bg-white text-black flex items-center justify-center hover:bg-white/90 transition shadow-lg shadow-black/40"
            title={playerState.playing ? "Pause (Space)" : "Play (Space)"}
          >
            {#if playerState.playing}
              <Pause size={22} fill="currentColor" />
            {:else}
              <Play size={22} fill="currentColor" class="ml-0.5" />
            {/if}
          </button>
          <button
            onclick={() => playNextQueueItem()}
            class="text-[var(--muted)] hover:text-[var(--text)] transition"
            title="Next (Ctrl+→)"
          >
            <SkipForward size={24} />
          </button>
        </div>
        </div>
      </div>

      <div class="relative w-1/2 h-full min-h-0 min-w-0 overflow-hidden">
        {#key track.path}
        <div
          class="absolute inset-0 h-full w-full"
          in:fade={{ duration: LYRICS_IN_MS, delay: LYRICS_IN_DELAY_MS }}
          out:fade={{ duration: LYRICS_OUT_MS }}
        >
        {#if !loaded}
          {#if showLoading}
            <div class="h-full flex items-center justify-center text-[var(--muted)] px-8">
              Loading…
            </div>
          {/if}
        {:else if lines.length === 0}
          <div class="h-full flex flex-col items-center justify-center gap-3 text-center text-[var(--muted)] px-8">
            <span>
              {#if fetching}
                Searching LRCLIB…
              {:else if fetchError}
                No lyrics found online.
              {:else}
                No lyrics found for this track
              {/if}
            </span>
            {#if !fetching}
              <button
                onclick={fetchLyrics}
                class="px-3 py-1.5 rounded-lg border border-[var(--border)] text-xs text-[var(--accent)] hover:bg-[var(--panel-hover)] transition"
              >
                {fetchError ? "Try again" : "Find lyrics"}
              </button>
            {/if}
          </div>
        {:else}
          <div
            bind:this={listEl}
            class="lyrics-mask h-full overflow-y-auto overflow-x-hidden overscroll-contain px-8"
            style="scrollbar-width: none;"
          >
            <div class="flex flex-col items-start gap-4 py-[38vh]">
              {#each lines as line, i}
                {@const dist = Math.abs(i - activeIndex)}
                <button
                  data-idx={i}
                  onclick={() => seekToLine(line)}
                  class="lyric-line block max-w-full whitespace-normal break-words text-left rounded-lg px-2 py-1 {lyricsSynced
                    ? i === activeIndex
                      ? 'lyric-active text-[var(--accent)]'
                      : 'lyric-idle text-[var(--muted)] hover:text-[var(--text)]'
                    : 'lyric-plain text-[var(--text)]'}"
                  style={!lyricsSynced
                    ? "opacity: 0.9;"
                    : i === activeIndex
                      ? ""
                      : dist <= 2
                        ? "opacity: 0.7;"
                        : "opacity: 0.35;"}
                  title={lyricsSynced ? `Jump to ${formatDuration(Math.floor(line.time))}` : undefined}
                >
                  {line.text || "♪"}
                </button>
              {/each}
            </div>
          </div>
        {/if}
        </div>
        {/key}
      </div>
    </div>
  {/if}
</div>

<style>
  .theater-root {
    --bg: #0a0a0d;
    --panel: rgba(255, 255, 255, 0.08);
    --panel-hover: rgba(255, 255, 255, 0.14);
    --border: rgba(255, 255, 255, 0.14);
    --text: #ffffff;
    --muted: rgba(255, 255, 255, 0.55);
    --accent: #ffffff;
    color: #ffffff;
  }
  .aura {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    filter: blur(80px) saturate(1.2);
    opacity: 0.5;
  }
  .theater-vignette {
    background: radial-gradient(
      ellipse at center,
      transparent 38%,
      rgba(10, 10, 13, 0.55) 72%,
      rgba(10, 10, 13, 0.92) 100%
    );
  }
  .cover-art {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .aura-blob {
    position: absolute;
    width: 55vmax;
    height: 55vmax;
    border-radius: 50%;
    will-change: transform, opacity;
    transition: background-color var(--theater-fade, 900ms) ease;
  }
  .aura-a {
    top: -20%;
    left: -10%;
    animation: aura-drift-a 17s ease-in-out infinite alternate,
      aura-pulse 11s ease-in-out infinite alternate;
  }
  .aura-b {
    bottom: -25%;
    right: -12%;
    animation: aura-drift-b 19s ease-in-out infinite alternate,
      aura-pulse 13s ease-in-out infinite alternate;
    animation-delay: -4s, -3s;
  }
  .aura-c {
    top: 30%;
    left: 40%;
    width: 40vmax;
    height: 40vmax;
    animation: aura-drift-c 21s ease-in-out infinite alternate,
      aura-pulse 15s ease-in-out infinite alternate;
    animation-delay: -9s, -7s;
  }
  @keyframes aura-drift-a {
    0% { transform: translate3d(0, 0, 0) scale(1); }
    100% { transform: translate3d(14vw, 10vh, 0) scale(1.15); }
  }
  @keyframes aura-drift-b {
    0% { transform: translate3d(0, 0, 0) scale(1.05); }
    100% { transform: translate3d(-16vw, -12vh, 0) scale(0.92); }
  }
  @keyframes aura-drift-c {
    0% { transform: translate3d(0, 0, 0) scale(0.95); }
    100% { transform: translate3d(-10vw, 14vh, 0) scale(1.1); }
  }
  @keyframes aura-pulse {
    0% { opacity: 0.35; }
    50% { opacity: 0.7; }
    100% { opacity: 0.4; }
  }

  .cover-wrap {
    border-radius: 1rem;
    flex-shrink: 0;
    transition:
      transform 380ms cubic-bezier(0.34, 1.56, 0.64, 1),
      filter 380ms ease,
      box-shadow 380ms ease;
    will-change: transform;
  }
  .cover-playing {
    transform: scale(1);
    filter: drop-shadow(0 24px 40px rgba(0, 0, 0, 0.55));
  }
  .cover-paused {
    transform: scale(0.96);
    filter: brightness(0.82) drop-shadow(0 12px 24px rgba(0, 0, 0, 0.4));
  }
  .cover-shell {
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.02);
  }
  .cover-paused .cover-shell {
    box-shadow: 0 0 40px 0 color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .lyrics-mask {
    -webkit-mask-image: linear-gradient(
      to bottom,
      transparent 0%,
      black 12%,
      black 88%,
      transparent 100%
    );
    mask-image: linear-gradient(
      to bottom,
      transparent 0%,
      black 12%,
      black 88%,
      transparent 100%
    );
  }
  .lyric-line {
    transition:
      transform 320ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 320ms ease,
      color 320ms ease,
      font-size 320ms ease;
    transform-origin: left center;
    font-size: 1.25rem;
    line-height: 1.4;
    white-space: normal;
    overflow-wrap: anywhere;
    word-break: break-word;
  }
  .lyric-active {
    max-width: 90%;
    font-size: 1.875rem;
    font-weight: 600;
    transform: scale(1.08);
    opacity: 1;
  }
  .lyric-idle {
    transform: scale(1);
  }
  @media (prefers-reduced-motion: reduce) {
    .aura-blob,
    .cover-wrap,
    .lyric-line {
      animation: none;
      transition: none;
    }
  }
</style>