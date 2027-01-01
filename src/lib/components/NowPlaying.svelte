<script lang="ts">
  import type { Track } from "../types";
  import { albumArtistOf } from "../library.svelte";
  import { formatBadge, formatDuration } from "../mock";
  import { parseLyrics, findActiveIndex, type LyricLine } from "../lyrics";
  import { invoke } from "@tauri-apps/api/core";
  import { notifyError } from "../toast.svelte";
  import Maximize2 from "lucide-svelte/icons/maximize-2";
  import Visualizer from "./Visualizer.svelte";
  import { onMount } from "svelte";

  let {
    track,
    coverUrl,
    queue = [],
    queueIndex = -1,
    showLyrics = false,
    playing = false,
    onOpenTheater,
    onGoToAlbum,
    onGoToArtist,
  }: {
    track: Track | null;
    coverUrl: (t: Track | null) => string | null;
    queue?: Track[];
    queueIndex?: number;
    showLyrics?: boolean;
    playing?: boolean;
    onOpenTheater?: () => void;
    onGoToAlbum?: (t: Track) => void;
    onGoToArtist?: (t: Track) => void;
  } = $props();

  let upNext = $derived(
    queueIndex >= 0 ? queue.slice(queueIndex + 1, queueIndex + 4) : []
  );

  let formatLabel = $derived(
    track ? track.path.split(".").pop()?.toUpperCase() ?? "AUDIO" : ""
  );

  let sampleRateLabel = $derived(
    track?.sample_rate_hz
      ? track.sample_rate_hz % 1000 === 0
        ? `${track.sample_rate_hz / 1000} kHz`
        : `${(track.sample_rate_hz / 1000).toFixed(1)} kHz`
      : null
  );

  let lyricLines = $state<LyricLine[]>([]);
  let lyricsSynced = $state(false);
  let lyricsLoaded = $state(false);
  let activeIndex = $state(-1);
  let lyricsEl: HTMLDivElement | undefined = $state();
  let currentTrackPath = $state<string | null>(null);
  let fetching = $state(false);
  let fetchError = $state(false);

  onMount(() => {
    const onLyricsReady = (e: Event) => {
      const detail = (e as CustomEvent<{ path: string; raw: string }>).detail;
      if (!detail || detail.path !== track?.path) return;
      const parsed = parseLyrics(detail.raw);
      lyricLines = parsed.lines;
      lyricsSynced = parsed.synced;
      lyricsLoaded = true;
      fetchError = false;
      activeIndex = -1;
    };
    window.addEventListener("lokalmusic:lyrics-ready", onLyricsReady);
    return () => window.removeEventListener("lokalmusic:lyrics-ready", onLyricsReady);
  });

  $effect(() => {
    const t = track;
    if (!t) {
      lyricLines = [];
      lyricsSynced = false;
      lyricsLoaded = false;
      activeIndex = -1;
      currentTrackPath = null;
      fetchError = false;
      fetching = false;
      return;
    }
    if (currentTrackPath === t.path) return;
    currentTrackPath = t.path;
    lyricLines = [];
    lyricsSynced = false;
    lyricsLoaded = false;
    activeIndex = -1;
    fetchError = false;
    fetching = false;
    invoke<string | null>("load_lyrics", { path: t.path })
      .then((raw) => {
        const parsed = raw ? parseLyrics(raw) : { synced: false, lines: [] };
        lyricLines = parsed.lines;
        lyricsSynced = parsed.synced;
      })
      .catch(() => {
        lyricLines = [];
        lyricsSynced = false;
      })
      .finally(() => {
        lyricsLoaded = true;
      });
  });

  $effect(() => {
    const path = track?.path;
    if (!lyricsEl) return;
    void path;
    lyricsEl.scrollTop = 0;
  });

  $effect(() => {
    if (!showLyrics || !track || !lyricsSynced) {
      activeIndex = -1;
      return;
    }
    const interval = setInterval(async () => {
      try {
        const pos = await invoke<number>("get_position");
        const idx = findActiveIndex(lyricLines, pos);
        if (idx !== activeIndex) {
          activeIndex = idx;
          scrollToActive();
        }
      } catch {}
    }, 250);
    return () => clearInterval(interval);
  });

  function scrollToActive() {
    if (!lyricsEl || activeIndex < 0) return;
    const el = lyricsEl.querySelector<HTMLElement>(`[data-idx="${activeIndex}"]`);
    if (!el) return;
    const listRect = lyricsEl.getBoundingClientRect();
    const elRect = el.getBoundingClientRect();
    const targetTop =
      elRect.top - listRect.top + lyricsEl.scrollTop - (listRect.height - elRect.height) / 2;
    lyricsEl.scrollTo({ top: Math.max(0, targetTop), behavior: "smooth" });
  }

  function seekToLine(line: LyricLine) {
    if (!lyricsSynced || !Number.isFinite(line.time)) return;
    const secs = Math.max(0, Math.floor(line.time));
    invoke("seek_audio", { secs }).catch(() => {});
  }

  async function fetchLyrics() {
    if (!track || fetching) return;
    fetching = true;
    fetchError = false;
    try {
      const raw = await invoke<string | null>("fetch_lyrics", {
        path: track.path,
        artist: track.artist,
        title: track.title,
        album: track.album,
        durationSecs: track.duration_secs,
      });
      const parsed = raw ? parseLyrics(raw) : { synced: false, lines: [] };
      lyricLines = parsed.lines;
      lyricsSynced = parsed.synced;
      if (!raw) fetchError = true;
      activeIndex = -1;
      if (raw) {
        window.dispatchEvent(
          new CustomEvent("lokalmusic:lyrics-ready", { detail: { path: track.path, raw } })
        );
      }
    } catch (e) {
      fetchError = true;
      notifyError("Lyrics lookup failed", e);
    } finally {
      fetching = false;
      lyricsLoaded = true;
    }
  }
</script>

<aside class="w-72 bg-[var(--panel)] border-l border-[var(--border)] flex flex-col p-4 shrink-0 overflow-hidden">
  <div class="text-xs font-medium text-[var(--muted)] uppercase tracking-wider mb-4 shrink-0">
    Now Playing
  </div>

  {#if track}
    <button
      onclick={() => onGoToAlbum?.(track)}
      class="aspect-square w-full rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-900 border border-[var(--border)] flex items-center justify-center mb-4 overflow-hidden hover:border-[var(--accent)] transition shrink-0"
      title="Go to album"
    >
      {#if coverUrl(track)}
        <img src={coverUrl(track)} alt={track.album} class="w-full h-full object-cover" />
      {:else}
        <div class="text-4xl opacity-30">♪</div>
      {/if}
    </button>

    <div class="text-center shrink-0">
      <button
        onclick={() => onGoToAlbum?.(track)}
        class="font-semibold text-base truncate max-w-full hover:text-[var(--accent)] transition"
        title={track.album}
      >
        {track.title}
      </button>
      <button
        onclick={() => onGoToArtist?.(track)}
        class="block mx-auto text-sm text-[var(--muted)] truncate max-w-full mt-0.5 hover:text-[var(--text)] transition"
        title={albumArtistOf(track)}
      >
        {albumArtistOf(track)}
      </button>
      <div class="inline-block mt-2 px-2.5 py-1 rounded-full bg-[var(--bg)] border border-[var(--border)] text-[11px] text-[var(--muted)]">
        {formatBadge(track)}
      </div>
    </div>

    {#if showLyrics}
      <div class="mt-5 flex-1 min-h-0 flex flex-col">
        <div class="flex items-center justify-between mb-2 shrink-0">
          <div class="text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
            Lyrics
          </div>
          <div class="flex items-center gap-2">
            {#if lyricsLoaded && lyricLines.length === 0}
              <button
                onclick={fetchLyrics}
                disabled={fetching}
                class="text-[10px] text-[var(--accent)] hover:brightness-110 transition disabled:opacity-50"
              >
                {fetching ? "Fetching…" : "Find lyrics"}
              </button>
            {/if}
            {#if onOpenTheater}
              <button
                onclick={onOpenTheater}
                class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
                title="Theater lyrics"
              >
                <Maximize2 size={12} />
              </button>
            {/if}
          </div>
        </div>
        {#if !lyricsLoaded}
          <div class="text-[11px] text-[var(--muted)]">Loading…</div>
        {:else if lyricLines.length === 0}
          <div class="text-[11px] text-[var(--muted)]">
            {#if fetching}
              Searching LRCLIB…
            {:else if fetchError}
              No lyrics found online.
            {:else}
              No lyrics found for this track.
            {/if}
          </div>
        {:else}
          <div
            bind:this={lyricsEl}
            class="flex-1 overflow-y-auto overscroll-contain space-y-2 pr-1 text-center"
            style="scrollbar-width: none;"
          >
            {#each lyricLines as line, i}
              <button
                data-idx={i}
                onclick={() => seekToLine(line)}
                class="block w-full text-sm leading-snug transition-colors rounded-md px-1 py-0.5 {lyricsSynced
                  ? 'hover:bg-[var(--panel-hover)]'
                  : 'cursor-default'} {lyricsSynced && i === activeIndex
                  ? 'text-[var(--accent)] font-medium'
                  : lyricsSynced
                    ? 'text-[var(--muted)]'
                    : 'text-[var(--text)]'}"
                title={lyricsSynced ? `Jump to ${formatDuration(Math.floor(line.time))}` : undefined}
              >
                {line.text || "♪"}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {:else}
      <div class="mt-4 rounded-xl bg-[var(--bg)] border border-[var(--border)] p-2.5 shrink-0">
        <div class="flex items-center justify-between mb-1.5">
          <div class="text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
            Spectrum
          </div>
          {#if playing}
            <span class="flex items-center gap-1 text-[9px] uppercase tracking-wider text-[var(--accent)]">
              <span class="w-1 h-1 rounded-full bg-[var(--accent)] animate-pulse"></span>
              Live
            </span>
          {/if}
        </div>
        <Visualizer {playing} bands={40} class="w-full h-14" />
      </div>

      <div class="mt-4 rounded-xl bg-[var(--bg)] border border-[var(--border)] p-3 text-[11px] shrink-0">
        <div class="text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider mb-2">
          Track Info
        </div>
        <dl class="space-y-1.5">
          <div class="flex items-center justify-between gap-3">
            <dt class="text-[var(--muted)]">Format</dt>
            <dd class="text-[var(--text)] font-medium">{formatLabel}</dd>
          </div>
          {#if sampleRateLabel}
            <div class="flex items-center justify-between gap-3">
              <dt class="text-[var(--muted)]">Sample rate</dt>
              <dd class="text-[var(--text)] font-medium">{sampleRateLabel}</dd>
            </div>
          {/if}
          {#if track.bit_depth}
            <div class="flex items-center justify-between gap-3">
              <dt class="text-[var(--muted)]">Bit depth</dt>
              <dd class="text-[var(--text)] font-medium">{track.bit_depth}-bit</dd>
            </div>
          {/if}
          {#if track.bitrate_kbps}
            <div class="flex items-center justify-between gap-3">
              <dt class="text-[var(--muted)]">Bitrate</dt>
              <dd class="text-[var(--text)] font-medium">{track.bitrate_kbps} kbps</dd>
            </div>
          {/if}
          <div class="flex items-center justify-between gap-3">
            <dt class="text-[var(--muted)]">Duration</dt>
            <dd class="text-[var(--text)] font-medium">{formatDuration(track.duration_secs)}</dd>
          </div>
        </dl>
        <div class="mt-2.5 pt-2.5 border-t border-[var(--border)]">
          <div class="text-[10px] text-[var(--muted)] mb-0.5">File</div>
          <div class="text-[10px] text-[var(--muted)] truncate" title={track.path}>{track.path}</div>
        </div>
      </div>

      <div class="mt-5">
        <div class="text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider mb-2">
          Up Next
        </div>
        {#if upNext.length === 0}
          <div class="text-[11px] text-[var(--muted)] px-1">Nothing queued after this</div>
        {:else}
          <div class="space-y-1">
            {#each upNext as t}
              <div class="flex items-center gap-2.5 p-1.5 rounded-lg hover:bg-[var(--panel-hover)] transition">
                <div class="w-8 h-8 rounded-md bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
                  {#if coverUrl(t)}
                    <img src={coverUrl(t)} alt="" class="w-full h-full object-cover" />
                  {:else}
                    <span class="text-xs opacity-30">♪</span>
                  {/if}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-[11px] font-medium truncate">{t.title}</div>
                  <div class="text-[10px] text-[var(--muted)] truncate">{t.artist}</div>
                </div>
                <span class="text-[10px] text-[var(--muted)] shrink-0 tabular-nums">
                  {formatDuration(t.duration_secs)}
                </span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  {:else}
    <div class="flex-1 flex flex-col items-center justify-center text-center text-[var(--muted)]">
      <div class="text-4xl opacity-25 mb-3">♪</div>
      <div class="text-xs">Nothing playing</div>
      <div class="text-[11px] opacity-70 mt-1">Select a track to start</div>
    </div>
  {/if}
</aside>