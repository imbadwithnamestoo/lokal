<script lang="ts">
  import type { Track } from "../types";
  import TrackTable from "./TrackTable.svelte";

  let {
    tracks,
    displayed,
    favoriteAlbums,
    selectedId,
    openMenuTrackId,
    filter = $bindable("All"),
    coverUrl,
    onOpenAlbum,
    onGoToAlbums,
    onRowClick,
    onToggleMenu,
    onCloseMenu,
    onPlay,
    onPlayNext,
    onAddToQueue,
    onGoToAlbum,
    onGoToArtist,
  }: {
    tracks: Track[];
    displayed: Track[];
    favoriteAlbums: any[];
    selectedId: string | null;
    openMenuTrackId: string | null;
    filter?: "All" | "Hi-Res";
    coverUrl: (t: Track | null) => string | null;
    onOpenAlbum: (key: string) => void;
    onGoToAlbums: () => void;
    onRowClick: (t: Track) => void;
    onToggleMenu: (id: string) => void;
    onCloseMenu: () => void;
    onPlay: (t: Track) => void;
    onPlayNext: (t: Track) => void;
    onAddToQueue: (t: Track) => void;
    onGoToAlbum: (t: Track) => void;
    onGoToArtist: (t: Track) => void;
  } = $props();
</script>

{#if tracks.length > 0}
  <section>
    <h2 class="text-sm font-semibold mb-3">Favorite Albums</h2>
    {#if favoriteAlbums.length === 0}
      <div class="text-xs text-[var(--muted)] bg-[var(--panel)] border border-[var(--border)] rounded-xl px-4 py-6">
        No favorites yet. Go to
        <button onclick={onGoToAlbums} class="text-[var(--accent)] underline">Albums</button>
        and click the ♡ on any album.
      </div>
    {:else}
      <div class="grid grid-cols-5 gap-4">
        {#each favoriteAlbums as a}
          <button onclick={() => onOpenAlbum(a.key)} class="text-left group">
            <div class="aspect-square rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] mb-2 flex items-center justify-center overflow-hidden group-hover:border-[var(--accent)] transition">
              {#if coverUrl(a.cover)}
                <img src={coverUrl(a.cover)} alt={a.album} class="w-full h-full object-cover" />
              {:else}
                <span class="text-2xl opacity-30">♪</span>
              {/if}
            </div>
            <div class="text-xs font-medium truncate">{a.album}</div>
            <div class="text-[11px] text-[var(--muted)] truncate">{a.artist}</div>
          </button>
        {/each}
      </div>
    {/if}
  </section>

  <section>
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-sm font-semibold">All Tracks</h2>
      <div class="flex gap-1.5">
        {#each ["All", "Hi-Res"] as f}
          <button
            onclick={() => (filter = f as "All" | "Hi-Res")}
            class="px-2.5 py-1 rounded-md text-xs {filter === f
              ? 'bg-[var(--accent)] text-white'
              : 'bg-[var(--panel)] text-[var(--muted)] hover:text-[var(--text)]'}"
          >
            {f}
          </button>
        {/each}
      </div>
    </div>

    <TrackTable
      tracks={displayed}
      {selectedId}
      {openMenuTrackId}
      onRowClick={onRowClick}
      {onToggleMenu}
      {onCloseMenu}
      {onPlay}
      {onPlayNext}
      {onAddToQueue}
      {onGoToAlbum}
      {onGoToArtist}
    />
  </section>
{/if}