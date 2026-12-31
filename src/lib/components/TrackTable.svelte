<script lang="ts">
  import type { PlayStats, Track } from "../types";
  import { formatDuration, formatBadge } from "../mock";
  import { formatLastPlayed } from "../history.svelte";
  import { defaultSortDir, type TrackSort, type TrackSortKey } from "../trackSort";
  import TrackMenu from "./TrackMenu.svelte";
  import X from "lucide-svelte/icons/x";
  import Check from "lucide-svelte/icons/check";
  import GripVertical from "lucide-svelte/icons/grip-vertical";
  import ArrowUp from "lucide-svelte/icons/arrow-up";
  import ArrowDown from "lucide-svelte/icons/arrow-down";
  import ArrowUpDown from "lucide-svelte/icons/arrow-up-down";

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
    showYear = false,
    showPlays = false,
    showLastPlayed = false,
    sort = null,
    onSortChange,
    playStats,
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
    showYear?: boolean;
    showPlays?: boolean;
    showLastPlayed?: boolean;
    sort?: TrackSort | null;
    onSortChange?: (sort: TrackSort) => void;
    playStats?: Record<string, PlayStats>;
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

  const PAGE_SIZE = 120;
  let renderLimit = $state(PAGE_SIZE);
  let sentinel: HTMLDivElement | undefined = $state();
  let lastTracks: Track[] | null = null;

  let visibleCount = $derived(Math.min(renderLimit, tracks.length));
  let visibleTracks = $derived(tracks.slice(0, visibleCount));

  $effect(() => {
    if (lastTracks !== tracks) {
      lastTracks = tracks;
      renderLimit = PAGE_SIZE;
    }
  });

  $effect(() => {
    const el = sentinel;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          renderLimit = Math.min(tracks.length, renderLimit + PAGE_SIZE);
        }
      },
      { rootMargin: "800px 0px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  });

  const multiDiscAlbums = $derived.by(() => {
    const discsByAlbum = new Map<string, Set<number>>();
    for (const track of tracks) {
      const album = (track.album ?? "").trim().toLowerCase();
      if (!album) continue;
      let discs = discsByAlbum.get(album);
      if (!discs) {
        discs = new Set<number>();
        discsByAlbum.set(album, discs);
      }
      const disc =
        track.disc_number && track.disc_number > 0 ? track.disc_number : 1;
      discs.add(disc);
    }
    const multi = new Set<string>();
    for (const [album, discs] of discsByAlbum) {
      if (discs.size > 1) multi.add(album);
    }
    return multi;
  });

  function trackNumberLabel(track: Track, index: number): string {
    if (!track.track_number) return String(index + 1).padStart(2, "0");
    const trackNumber = String(track.track_number).padStart(2, "0");
    const album = (track.album ?? "").trim().toLowerCase();
    if (multiDiscAlbums.has(album)) {
      const disc =
        track.disc_number && track.disc_number > 0 ? track.disc_number : 1;
      return `${disc}-${trackNumber}`;
    }
    return trackNumber;
  }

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

  function handleSort(key: TrackSortKey) {
    if (!onSortChange) return;
    if (key === "default") {
      onSortChange({ key: "default", dir: "asc" });
      return;
    }
    if (sort?.key === key) {
      onSortChange({ key, dir: sort.dir === "asc" ? "desc" : "asc" });
    } else {
      onSortChange({ key, dir: defaultSortDir(key) });
    }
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

{#snippet sortableHeader(label: string, key: TrackSortKey, extraClass = "")}
  <th class="py-2 pr-3 font-medium {extraClass}">
    {#if onSortChange}
      <button
        type="button"
        onclick={() => handleSort(key)}
        class="inline-flex items-center gap-1 hover:text-[var(--text)] transition-colors {sort?.key ===
        key
          ? 'text-[var(--text)]'
          : ''}"
        title={key === "default" ? "Default order" : `Sort by ${label}`}
      >
        {label}
        {#if sort?.key === key}
          {#if sort.dir === "asc"}
            <ArrowUp size={11} />
          {:else}
            <ArrowDown size={11} />
          {/if}
        {:else}
          <ArrowUpDown size={11} class="opacity-40" />
        {/if}
      </button>
    {:else}
      {label}
    {/if}
  </th>
{/snippet}

<table class="w-full text-left border-collapse">
  <thead>
    <tr class="text-[11px] text-[var(--muted)] border-b border-[var(--border)]">
      {@render sortableHeader("#", "default", "w-10")}
      {@render sortableHeader("Title", "title")}
      {#if showArtist}
        {@render sortableHeader("Artist", "artist")}
      {/if}
      {#if showAlbum}
        {@render sortableHeader("Album", "album")}
      {/if}
      {#if showYear}
        {@render sortableHeader("Year", "year")}
      {/if}
      <th class="py-2 pr-3 font-medium">Format</th>
      {#if showPlays}
        {@render sortableHeader("Plays", "plays")}
      {/if}
      {#if showLastPlayed}
        {@render sortableHeader("Last played", "last_played")}
      {/if}
      {@render sortableHeader("Duration", "duration", "text-right")}
      <th class="py-2 w-16"></th>
    </tr>
  </thead>
  <tbody>
    {#each visibleTracks as track, i}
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
              {trackNumberLabel(track, i)}
            {/if}
          </div>
        </td>
        <td class="py-2.5 pr-3 max-w-[280px]">
          <div class="flex items-center gap-3 min-w-0">
            {#if showAlbum}
              <div class="w-10 h-10 rounded-lg bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
                {#if coverUrl(track)}
                  <img
                    src={coverUrl(track)}
                    alt=""
                    loading="lazy"
                    decoding="async"
                    class="w-full h-full object-cover"
                  />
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
        {#if showYear}
          <td class="py-2.5 pr-3 text-xs text-[var(--muted)] tabular-nums">{track.year ?? "—"}</td>
        {/if}
        <td class="py-2.5 pr-3">
          <span class="px-2 py-0.5 rounded bg-[var(--accent)]/15 text-[var(--accent)] text-[10px] font-medium">
            {formatBadge(track)}
          </span>
        </td>
        {#if showPlays}
          <td class="py-2.5 pr-3 text-xs text-[var(--muted)] tabular-nums">
            {playStats?.[track.id]?.play_count ?? 0}
          </td>
        {/if}
        {#if showLastPlayed}
          <td class="py-2.5 pr-3 text-xs text-[var(--muted)] whitespace-nowrap">
            {formatLastPlayed(playStats?.[track.id]?.last_played_secs)}
          </td>
        {/if}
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

{#if visibleCount < tracks.length}
  <div bind:this={sentinel} class="h-px w-full" aria-hidden="true"></div>
{/if}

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