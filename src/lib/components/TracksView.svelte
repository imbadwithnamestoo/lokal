<script lang="ts">
  import type { Track } from "../types";
  import TrackTable from "./TrackTable.svelte";
  import Play from "lucide-svelte/icons/play";
  import Shuffle from "lucide-svelte/icons/shuffle";

  let {
    displayed,
    selectedId,
    playing = false,
    openMenuTrackId,
    playlists = [],
    pickedIds = [],
    anchorId = null,
    filter = $bindable("All"),
    coverUrl,
    onPlayAll,
    onShuffleAll,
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
    displayed: Track[];
    selectedId: string | null;
    playing?: boolean;
    openMenuTrackId: string | null;
    playlists?: { id: string; name: string }[];
    pickedIds?: string[];
    anchorId?: string | null;
    filter?: "All" | "Hi-Res";
    coverUrl: (t: Track | null) => string | null;
    onPlayAll: (tracks: Track[]) => void;
    onShuffleAll: (tracks: Track[]) => void;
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
</script>

<div class="flex items-center justify-between mb-4">
  <div class="flex items-center gap-3">
    <h2 class="text-sm font-semibold">All Tracks ({displayed.length})</h2>
    <div class="flex items-center gap-2">
      <button
        onclick={() => onPlayAll(displayed)}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition"
      >
        <Play size={13} fill="currentColor" />
        Play
      </button>
      <button
        onclick={() => onShuffleAll(displayed)}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition"
      >
        <Shuffle size={13} />
        Shuffle
      </button>
    </div>
  </div>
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