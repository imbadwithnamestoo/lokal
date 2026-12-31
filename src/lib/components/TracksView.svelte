<script lang="ts">
  import type { PlayStats, Track } from "../types";
  import TrackTable from "./TrackTable.svelte";
  import Select from "./Select.svelte";
  import Play from "lucide-svelte/icons/play";
  import Shuffle from "lucide-svelte/icons/shuffle";
  import ArrowUp from "lucide-svelte/icons/arrow-up";
  import ArrowDown from "lucide-svelte/icons/arrow-down";
  import {
    defaultSortDir,
    type TrackSort,
    type TrackSortKey,
  } from "../trackSort";

  let {
    displayed,
    selectedId,
    playing = false,
    openMenuTrackId,
    playlists = [],
    pickedIds = [],
    anchorId = null,
    filter = $bindable("All"),
    heading = "All Tracks",
    sort = { key: "default", dir: "asc" } as TrackSort,
    onSortChange,
    playStats = {},
    showYear = true,
    showPlays = false,
    showLastPlayed = false,
    emptyMessage = "",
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
    heading?: string;
    sort?: TrackSort;
    onSortChange?: (sort: TrackSort) => void;
    playStats?: Record<string, PlayStats>;
    showYear?: boolean;
    showPlays?: boolean;
    showLastPlayed?: boolean;
    emptyMessage?: string;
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

  const sortOptions: { value: TrackSortKey; label: string }[] = [
    { value: "default", label: "Default order" },
    { value: "title", label: "Title" },
    { value: "artist", label: "Artist" },
    { value: "album", label: "Album" },
    { value: "year", label: "Year" },
    { value: "duration", label: "Duration" },
    { value: "added", label: "Date added" },
    { value: "plays", label: "Play count" },
    { value: "last_played", label: "Last played" },
  ];

  function selectSort(value: string) {
    const key = value as TrackSortKey;
    onSortChange?.({ key, dir: defaultSortDir(key) });
  }

  function toggleSortDirection() {
    if (!onSortChange || sort.key === "default") return;
    onSortChange({ ...sort, dir: sort.dir === "asc" ? "desc" : "asc" });
  }
</script>

<div class="flex items-center justify-between gap-3 flex-wrap mb-4">
  <div class="flex items-center gap-3">
    <h2 class="text-sm font-semibold">{heading} ({displayed.length})</h2>
    <div class="flex items-center gap-2">
      <button
        onclick={() => onPlayAll(displayed)}
        disabled={displayed.length === 0}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-40 disabled:cursor-default"
      >
        <Play size={13} fill="currentColor" />
        Play
      </button>
      <button
        onclick={() => onShuffleAll(displayed)}
        disabled={displayed.length === 0}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40 disabled:cursor-default"
      >
        <Shuffle size={13} />
        Shuffle
      </button>
    </div>
  </div>
  <div class="flex items-center gap-2 flex-wrap">
    {#if onSortChange}
      <div class="flex items-center gap-1.5">
        <span class="text-[11px] text-[var(--muted)]">Sort</span>
        <div class="w-36">
          <Select
            value={sort.key}
            options={sortOptions}
            onchange={selectSort}
            ariaLabel="Sort tracks"
          />
        </div>
        <button
          type="button"
          onclick={toggleSortDirection}
          disabled={sort.key === "default"}
          class="w-7 h-7 rounded-lg flex items-center justify-center border border-[var(--border)] bg-[var(--panel)] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)]/60 transition disabled:opacity-35 disabled:cursor-default"
          title={sort.key === "default"
            ? "Default order"
            : sort.dir === "asc"
              ? "Ascending"
              : "Descending"}
          aria-label={sort.dir === "asc" ? "Sort ascending" : "Sort descending"}
        >
          {#if sort.dir === "asc"}
            <ArrowUp size={13} />
          {:else}
            <ArrowDown size={13} />
          {/if}
        </button>
      </div>
    {/if}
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
</div>

{#if displayed.length === 0 && emptyMessage}
  <div class="text-xs text-[var(--muted)] bg-[var(--panel)] border border-[var(--border)] rounded-xl px-4 py-8 text-center">
    {emptyMessage}
  </div>
{:else}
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
  {showYear}
  {showPlays}
  {showLastPlayed}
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
{/if}