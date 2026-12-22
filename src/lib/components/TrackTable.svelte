<script lang="ts">
  import type { Track } from "../types";
  import { formatDuration, formatBadge } from "../mock";
  import TrackMenu from "./TrackMenu.svelte";

  let {
    tracks,
    selectedId,
    openMenuTrackId,
    showAlbum = true,
    showArtist = true,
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
    selectedId: string | null;
    openMenuTrackId: string | null;
    showAlbum?: boolean;
    showArtist?: boolean;
    onRowClick: (track: Track) => void;
    onToggleMenu: (id: string) => void;
    onCloseMenu: () => void;
    onPlay: (t: Track) => void;
    onPlayNext: (t: Track) => void;
    onAddToQueue: (t: Track) => void;
    onGoToAlbum: (t: Track) => void;
    onGoToArtist: (t: Track) => void;
  } = $props();
</script>

<table class="w-full text-left border-collapse">
  <thead>
    <tr class="text-[11px] text-[var(--muted)] border-b border-[var(--border)]">
      <th class="py-2 pr-3 w-8 font-medium">#</th>
      <th class="py-2 pr-3 font-medium">Title</th>
      {#if showArtist}
        <th class="py-2 pr-3 font-medium">Artist</th>
      {/if}
      {#if showAlbum}
        <th class="py-2 pr-3 font-medium">Album</th>
      {/if}
      <th class="py-2 pr-3 font-medium">Format</th>
      <th class="py-2 text-right font-medium">Duration</th>
      <th class="py-2 w-8"></th>
    </tr>
  </thead>
  <tbody>
    {#each tracks as track, i}
      <tr
        onclick={() => onRowClick(track)}
        class="border-b border-[var(--border)]/50 hover:bg-[var(--panel-hover)] cursor-pointer transition-colors {selectedId === track.id
          ? 'bg-[var(--panel-hover)]'
          : ''}"
      >
        <td class="py-2.5 pr-3 text-xs text-[var(--muted)]">
          {track.track_number ? String(track.track_number).padStart(2, "0") : String(i + 1).padStart(2, "0")}
        </td>
        <td class="py-2.5 pr-3 text-sm font-medium truncate max-w-[200px]">{track.title}</td>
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
          <TrackMenu
            trackId={track.id}
            open={openMenuTrackId === track.id}
            onToggle={onToggleMenu}
            onClose={onCloseMenu}
            onPlay={() => onPlay(track)}
            onPlayNext={() => onPlayNext(track)}
            onAddToQueue={() => onAddToQueue(track)}
            onGoToAlbum={() => onGoToAlbum(track)}
            onGoToArtist={() => onGoToArtist(track)}
          />
        </td>
      </tr>
    {/each}
  </tbody>
</table>