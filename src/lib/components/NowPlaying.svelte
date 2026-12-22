<script lang="ts">
  import type { Track } from "../types";
  import { formatBadge } from "../mock";

  let {
    track,
    coverUrl,
    onGoToAlbum,
    onGoToArtist,
  }: {
    track: Track | null;
    coverUrl: string | null;
    onGoToAlbum?: (t: Track) => void;
    onGoToArtist?: (t: Track) => void;
  } = $props();
</script>

<aside class="w-72 bg-[var(--panel)] border-l border-[var(--border)] flex flex-col p-4 shrink-0 overflow-y-auto">
  <div class="text-xs font-medium text-[var(--muted)] uppercase tracking-wider mb-4">
    Now Playing
  </div>

  {#if track}
    <button
      onclick={() => onGoToAlbum?.(track)}
      class="aspect-square w-full rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-900 border border-[var(--border)] flex items-center justify-center mb-4 overflow-hidden hover:border-[var(--accent)] transition"
      title="Go to album"
    >
      {#if coverUrl}
        <img src={coverUrl} alt={track.album} class="w-full h-full object-cover" />
      {:else}
        <div class="text-4xl opacity-30">♪</div>
      {/if}
    </button>

    <div class="text-center">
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
      >
        {track.artist}
      </button>
      <div class="inline-block mt-2 px-2.5 py-1 rounded-full bg-[var(--bg)] border border-[var(--border)] text-[11px] text-[var(--muted)]">
        {formatBadge(track)}
      </div>
    </div>
  {:else}
    <div class="flex-1 flex flex-col items-center justify-center text-center text-[var(--muted)]">
      <div class="text-4xl opacity-25 mb-3">♪</div>
      <div class="text-xs">Nothing playing</div>
      <div class="text-[11px] opacity-70 mt-1">Select a track to start</div>
    </div>
  {/if}
</aside>