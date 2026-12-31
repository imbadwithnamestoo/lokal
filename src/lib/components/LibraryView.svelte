<script lang="ts">
  import type { PlayStats, Track } from "../types";
  import type { TrackSort } from "../trackSort";
  import TrackTable from "./TrackTable.svelte";
  import ChevronLeft from "lucide-svelte/icons/chevron-left";
  import ChevronRight from "lucide-svelte/icons/chevron-right";

  let {
    tracks,
    displayed,
    favoriteAlbums,
    selectedId,
    playing = false,
    openMenuTrackId,
    playlists = [],
    pickedIds = [],
    anchorId = null,
    filter = $bindable("All"),
    sort = null,
    onSortChange,
    playStats,
    coverUrl,
    onOpenAlbum,
    onGoToAlbums,
    onRowClick,
    onTogglePick,
    onPickRange,
    onToggleMenu,
    onCloseMenu,
    onContextMenu,
    onPlay,
    onPlayNext,
    onAddToQueue,
    onAddToPlaylist,
    onCreatePlaylistWith,
    onGoToAlbum,
    onGoToArtist,
    onEditMetadata,
  }: {
    tracks: Track[];
    displayed: Track[];
    favoriteAlbums: any[];
    selectedId: string | null;
    playing?: boolean;
    openMenuTrackId: string | null;
    playlists?: { id: string; name: string }[];
    pickedIds?: string[];
    anchorId?: string | null;
    filter?: "All" | "Hi-Res";
    sort?: TrackSort | null;
    onSortChange?: (sort: TrackSort) => void;
    playStats?: Record<string, PlayStats>;
    coverUrl: (t: Track | null) => string | null;
    onOpenAlbum: (key: string) => void;
    onGoToAlbums: () => void;
    onRowClick: (t: Track) => void;
    onTogglePick: (trackId: string) => void;
    onPickRange: (ids: string[]) => void;
    onToggleMenu: (id: string) => void;
    onCloseMenu: () => void;
    onContextMenu: (t: Track, x: number, y: number) => void;
    onPlay: (t: Track) => void;
    onPlayNext: (t: Track) => void;
    onAddToQueue: (t: Track) => void;
    onAddToPlaylist: (trackId: string, playlistId: string) => void;
    onCreatePlaylistWith: (trackId: string) => void;
    onGoToAlbum: (t: Track) => void;
    onGoToArtist: (t: Track) => void;
    onEditMetadata: (t: Track) => void;
  } = $props();

  let favRow: HTMLDivElement | undefined = $state();
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

  function updateScrollButtons() {
    if (!favRow) return;
    canScrollLeft = favRow.scrollLeft > 0;
    canScrollRight = favRow.scrollLeft + favRow.clientWidth < favRow.scrollWidth - 1;
  }

  function scrollFavorites(dir: -1 | 1) {
    if (!favRow) return;
    const amount = Math.max(favRow.clientWidth * 0.8, 200);
    favRow.scrollBy({ left: dir * amount, behavior: "smooth" });
  }

  $effect(() => {
    favoriteAlbums;
    if (!favRow) return;
    updateScrollButtons();
    const ro = new ResizeObserver(() => updateScrollButtons());
    ro.observe(favRow);
    return () => ro.disconnect();
  });
</script>

{#if tracks.length > 0}
  <section>
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-sm font-semibold">Favorite Albums</h2>
      {#if favoriteAlbums.length > 0}
        <div class="flex items-center gap-1">
          <button
            onclick={() => scrollFavorites(-1)}
            disabled={!canScrollLeft}
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)] transition disabled:opacity-30 disabled:cursor-default"
            title="Scroll left"
          >
            <ChevronLeft size={15} />
          </button>
          <button
            onclick={() => scrollFavorites(1)}
            disabled={!canScrollRight}
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)] transition disabled:opacity-30 disabled:cursor-default"
            title="Scroll right"
          >
            <ChevronRight size={15} />
          </button>
        </div>
      {/if}
    </div>
    {#if favoriteAlbums.length === 0}
      <div class="text-xs text-[var(--muted)] bg-[var(--panel)] border border-[var(--border)] rounded-xl px-4 py-6">
        No favorites yet. Go to
        <button onclick={onGoToAlbums} class="text-[var(--accent)] underline">Albums</button>
        and click the ♡ on any album.
      </div>
    {:else}
      <div
        bind:this={favRow}
        onscroll={updateScrollButtons}
        class="flex gap-4 overflow-x-auto pb-2 scroll-smooth snap-x snap-mandatory"
        style="scrollbar-width: none;"
      >
        {#each favoriteAlbums as a}
          <button
            onclick={() => onOpenAlbum(a.key)}
            class="text-left group shrink-0 snap-start"
            style="width: calc((100% - 4 * 1rem) / 5);"
          >
            <div class="aspect-square rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] mb-2 flex items-center justify-center overflow-hidden group-hover:border-[var(--accent)] transition">
              {#if coverUrl(a.cover)}
                <img
                  src={coverUrl(a.cover)}
                  alt={a.album}
                  loading="lazy"
                  decoding="async"
                  class="w-full h-full object-cover"
                />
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
      {playing}
      {openMenuTrackId}
      {playlists}
      {pickedIds}
      {anchorId}
      {sort}
      {onSortChange}
      {playStats}
      showYear
      {coverUrl}
      onRowClick={onRowClick}
      {onTogglePick}
      {onPickRange}
      {onToggleMenu}
      {onCloseMenu}
      {onContextMenu}
      {onPlay}
      {onPlayNext}
      {onAddToQueue}
      {onAddToPlaylist}
      {onCreatePlaylistWith}
      {onGoToAlbum}
      {onGoToArtist}
    {onEditMetadata}
    />
  </section>
{/if}