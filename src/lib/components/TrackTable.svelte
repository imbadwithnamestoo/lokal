<script lang="ts">
  import type { Track } from "../types";
  import { formatDuration, formatBadge } from "../mock";
  import TrackMenu from "./TrackMenu.svelte";
  import X from "lucide-svelte/icons/x";
  import Check from "lucide-svelte/icons/check";
  import GripVertical from "lucide-svelte/icons/grip-vertical";

  let {
    tracks,
    selectedId,
    playing = false,
    openMenuTrackId,
    playlists = [],
    pickedIds = [],
    anchorId = null,
    showAlbum = true,
    showArtist = true,
    coverUrl,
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
    onRemoveFromPlaylist,
    onReorder,
    onGoToAlbum,
    onGoToArtist,
    onEditMetadata,
  }: {
    tracks: Track[];
    selectedId: string | null;
    playing?: boolean;
    openMenuTrackId: string | null;
    playlists?: { id: string; name: string }[];
    pickedIds?: string[];
    anchorId?: string | null;
    showAlbum?: boolean;
    showArtist?: boolean;
    coverUrl: (t: Track | null) => string | null;
    onRowClick: (track: Track) => void;
    onTogglePick: (trackId: string) => void;
    onPickRange: (ids: string[]) => void;
    onToggleMenu: (id: string) => void;
    onCloseMenu: () => void;
    onContextMenu: (track: Track, x: number, y: number) => void;
    onPlay: (t: Track) => void;
    onPlayNext: (t: Track) => void;
    onAddToQueue: (t: Track) => void;
    onAddToPlaylist: (trackId: string, playlistId: string) => void;
    onCreatePlaylistWith: (trackId: string) => void;
    onRemoveFromPlaylist?: (trackId: string) => void;
    onReorder?: (fromIndex: number, toIndex: number) => void;
    onGoToAlbum: (t: Track) => void;
    onGoToArtist: (t: Track) => void;
    onEditMetadata: (t: Track) => void;
  } = $props();

  let dragIndex = $state<number | null>(null);
  let dropIndex = $state<number | null>(null);
  let dropAfter = $state(false);

  function handleDragStart(e: DragEvent, index: number) {
    if (!onReorder) return;
    dragIndex = index;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", String(index));
    }
  }

  function handleDragOver(e: DragEvent, index: number) {
    if (dragIndex === null || !onReorder) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    dropAfter = e.clientY > rect.top + rect.height / 2;
    dropIndex = index;
  }

  function resetDrag() {
    dragIndex = null;
    dropIndex = null;
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    if (dragIndex === null || dropIndex === null || !onReorder) {
      resetDrag();
      return;
    }
    const from = dragIndex;
    let to = dropAfter ? dropIndex + 1 : dropIndex;
    if (from < to) to -= 1;
    to = Math.max(0, Math.min(tracks.length - 1, to));
    resetDrag();
    if (to !== from) onReorder(from, to);
  }

  function handleRowClick(e: MouseEvent, track: Track, index: number) {
    if (e.ctrlKey || e.metaKey) {
      e.preventDefault();
      onTogglePick(track.id);
      return;
    }
    if (e.shiftKey) {
      e.preventDefault();
      const anchorIndex = anchorId ? tracks.findIndex((t) => t.id === anchorId) : -1;
      if (anchorIndex < 0) {
        onTogglePick(track.id);
        return;
      }
      const start = Math.min(anchorIndex, index);
      const end = Math.max(anchorIndex, index);
      const rangeIds = tracks.slice(start, end + 1).map((t) => t.id);
      const allPicked = rangeIds.every((id) => pickedIds.includes(id));
      if (allPicked) {
        for (const id of rangeIds) {
          if (pickedIds.includes(id)) onTogglePick(id);
        }
      } else {
        onPickRange(rangeIds);
      }
      return;
    }
    onRowClick(track);
  }
</script>

<table class="w-full text-left border-collapse">
  <thead>
    <tr class="text-[11px] text-[var(--muted)] border-b border-[var(--border)]">
      <th class="py-2 pr-3 w-10 font-medium">#</th>
      <th class="py-2 pr-3 font-medium">Title</th>
      {#if showArtist}
        <th class="py-2 pr-3 font-medium">Artist</th>
      {/if}
      {#if showAlbum}
        <th class="py-2 pr-3 font-medium">Album</th>
      {/if}
      <th class="py-2 pr-3 font-medium">Format</th>
      <th class="py-2 text-right font-medium">Duration</th>
      <th class="py-2 w-16"></th>
    </tr>
  </thead>
  <tbody>
    {#each tracks as track, i}
      {@const isCurrent = selectedId === track.id}
      {@const isPicked = pickedIds.includes(track.id)}
      <tr
        onclick={(e) => handleRowClick(e, track, i)}
        oncontextmenu={(e) => {
          e.preventDefault();
          onContextMenu(track, e.clientX, e.clientY);
        }}
        draggable={onReorder ? "true" : undefined}
        ondragstart={(e) => handleDragStart(e, i)}
        ondragover={(e) => handleDragOver(e, i)}
        ondrop={handleDrop}
        ondragend={resetDrag}
        class="border-b border-[var(--border)]/50 hover:bg-[var(--panel-hover)] cursor-pointer transition-colors {isPicked
          ? 'bg-[var(--accent)]/10'
          : isCurrent
            ? 'bg-[var(--panel-hover)]'
            : ''} {dragIndex === i ? 'opacity-50' : ''} {onReorder &&
        dropIndex === i
          ? dropAfter
            ? 'shadow-[inset_0_-2px_0_0_var(--accent)]'
            : 'shadow-[inset_0_2px_0_0_var(--accent)]'
          : ''}"
      >
        <td class="py-2.5 pr-3 text-xs text-[var(--muted)]">
          <div class="flex items-center gap-1.5">
            {#if onReorder}
              <span
                class="text-[var(--muted)] cursor-grab active:cursor-grabbing shrink-0"
                title="Drag to reorder"
              >
                <GripVertical size={13} />
              </span>
            {/if}
            {#if isPicked}
              <span class="flex items-center justify-center w-4 h-4 text-[var(--accent)]">
                <Check size={13} />
              </span>
            {:else if isCurrent}
              <span class="flex items-center justify-center w-4 h-4">
                {#if playing}
                  <span class="eq" aria-hidden="true">
                    <span></span>
                    <span></span>
                    <span></span>
                  </span>
                {:else}
                  <span class="w-1.5 h-1.5 rounded-full bg-[var(--accent)]"></span>
                {/if}
              </span>
            {:else}
              {track.track_number ? String(track.track_number).padStart(2, "0") : String(i + 1).padStart(2, "0")}
            {/if}
          </div>
        </td>
        <td class="py-2.5 pr-3 max-w-[280px]">
          <div class="flex items-center gap-3 min-w-0">
            {#if showAlbum}
              <div class="w-10 h-10 rounded-lg bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
                {#if coverUrl(track)}
                  <img src={coverUrl(track)} alt="" class="w-full h-full object-cover" />
                {:else}
                  <span class="text-sm opacity-30">♪</span>
                {/if}
              </div>
            {/if}
            <span class="text-sm font-medium truncate {isCurrent ? 'text-[var(--accent)]' : ''}">
              {track.title}
            </span>
          </div>
        </td>
        {#if showArtist}
          <td class="py-2.5 pr-3 text-sm text-[var(--muted)] truncate max-w-[140px]">{track.artist}</td>
        {/if}
        {#if showAlbum}
          <td class="py-2.5 pr-3 text-sm text-[var(--muted)] truncate max-w-[160px]">{track.album}</td>
        {/if}
        <td class="py-2.5 pr-3">
          <span class="px-2 py-0.5 rounded bg-[var(--accent)]/15 text-[var(--accent)] text-[10px] font-medium">
            {formatBadge(track)}
          </span>
        </td>
        <td class="py-2.5 text-right text-xs text-[var(--muted)]">{formatDuration(track.duration_secs)}</td>
        <td class="py-2.5 pl-1 text-right">
          <div class="flex items-center justify-end gap-1">
            {#if onRemoveFromPlaylist}
              <button
                onclick={(e) => {
                  e.stopPropagation();
                  onRemoveFromPlaylist(track.id);
                }}
                class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-red-400 hover:bg-[var(--bg)] transition"
                title="Remove from playlist"
              >
                <X size={14} />
              </button>
            {/if}
            <TrackMenu
              trackId={track.id}
              open={openMenuTrackId === track.id}
              {playlists}
              onToggle={onToggleMenu}
              onClose={onCloseMenu}
              onPlay={() => onPlay(track)}
              onPlayNext={() => onPlayNext(track)}
              onAddToQueue={() => onAddToQueue(track)}
              onAddToPlaylist={(playlistId) => onAddToPlaylist(track.id, playlistId)}
              onCreatePlaylistWith={() => onCreatePlaylistWith(track.id)}
              onRemoveFromPlaylist={onRemoveFromPlaylist ? () => onRemoveFromPlaylist(track.id) : undefined}
              onGoToAlbum={() => onGoToAlbum(track)}
              onGoToArtist={() => onGoToArtist(track)}
              onEditMetadata={() => onEditMetadata(track)}
            />
          </div>
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .eq {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 10px;
  }
  .eq span {
    display: block;
    width: 2px;
    background: var(--accent);
    border-radius: 1px;
    transform-origin: center;
    animation: eq 0.9s ease-in-out infinite;
  }
  .eq span:nth-child(1) {
    height: 10px;
    animation-delay: -0.2s;
  }
  .eq span:nth-child(2) {
    height: 10px;
    animation-delay: -0.5s;
  }
  .eq span:nth-child(3) {
    height: 10px;
    animation-delay: -0.8s;
  }
  @keyframes eq {
    0%, 100% { transform: scaleY(0.3); }
    50% { transform: scaleY(1); }
  }
</style>