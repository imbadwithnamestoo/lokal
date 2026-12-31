<script lang="ts">
  import type { Track } from "../types";
  import TrackTable from "./TrackTable.svelte";
  import Play from "lucide-svelte/icons/play";
  import Shuffle from "lucide-svelte/icons/shuffle";
  import Heart from "lucide-svelte/icons/heart";

  let {
    albums,
    selectedAlbum,
    selectedAlbumEntry = null,
    onSelectAlbum,
    favorites,
    selectedId,
    playing = false,
    openMenuTrackId,
    playlists = [],
    pickedIds = [],
    anchorId = null,
    coverUrl,
    onToggleFavorite,
    onPlayAlbum,
    onShuffleAlbum,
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
    albums: any[];
    selectedAlbum: string | null;
    selectedAlbumEntry?: any | null;
    onSelectAlbum: (key: string | null) => void;
    favorites: string[];
    selectedId: string | null;
    playing?: boolean;
    openMenuTrackId: string | null;
    playlists?: { id: string; name: string }[];
    pickedIds?: string[];
    anchorId?: string | null;
    coverUrl: (t: Track | null) => string | null;
    onToggleFavorite: (key: string) => void;
    onPlayAlbum: (tracks: Track[]) => void;
    onShuffleAlbum: (tracks: Track[]) => void;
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

  let entry = $derived(selectedAlbumEntry ?? albums.find((a) => a.key === selectedAlbum) ?? null);
</script>

{#if selectedAlbum}
  <button onclick={() => onSelectAlbum(null)} class="text-xs text-[var(--muted)] hover:text-[var(--text)] mb-4">
    ← Back to Albums
  </button>
  {#if entry}
    <div class="flex items-end gap-6 mb-6">
      <div class="w-40 h-40 rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
        {#if coverUrl(entry.cover)}
          <img
            src={coverUrl(entry.cover)}
            alt={entry.album}
            decoding="async"
            class="w-full h-full object-cover"
          />
        {:else}
          <span class="text-4xl opacity-30">♪</span>
        {/if}
      </div>
      <div class="flex-1 min-w-0">
        <div class="text-[11px] uppercase tracking-wider text-[var(--muted)] mb-1">Album</div>
        <div class="flex items-center gap-3">
          <h1 class="text-2xl font-bold truncate">{entry.album}</h1>
          <button
            onclick={() => onToggleFavorite(entry.key)}
            class="transition {favorites.includes(entry.key)
              ? 'text-[var(--accent)]'
              : 'text-[var(--muted)] hover:text-[var(--text)]'}"
            title="Favorite album"
          >
            <Heart size={18} fill={favorites.includes(entry.key) ? "currentColor" : "none"} />
          </button>
        </div>
        <div class="text-sm mt-1">
          <button
            onclick={() => onGoToArtist(entry.cover ?? entry.tracks[0])}
            class="text-[var(--muted)] hover:text-[var(--accent)] transition"
          >
            {entry.artist}
          </button>
          <span class="text-[var(--muted)]"> · {entry.tracks.length} tracks</span>
        </div>
        <div class="flex items-center gap-2 mt-4">
          <button
            onclick={() => onPlayAlbum(entry.tracks)}
            class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition"
          >
            <Play size={14} fill="currentColor" />
            Play
          </button>
          <button
            onclick={() => onShuffleAlbum(entry.tracks)}
            class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition"
          >
            <Shuffle size={14} />
            Shuffle
          </button>
        </div>
      </div>
    </div>
  {/if}

  <TrackTable
    tracks={entry?.tracks ?? []}
    {selectedId}
    {playing}
    {openMenuTrackId}
    {playlists}
    {pickedIds}
    {anchorId}
    showAlbum={false}
    showArtist={entry?.isVariousArtists ?? false}
    {coverUrl}
    onRowClick={(t) => onRowClick(t)}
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
{:else}
  <h2 class="text-sm font-semibold mb-4">Albums ({albums.length})</h2>
  <div class="grid grid-cols-5 gap-5">
    {#each albums as a (a.key)}
      <div class="cv-card text-left group relative">
        <button onclick={() => onSelectAlbum(a.key)} class="w-full text-left">
          <div class="relative aspect-square rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] mb-2 flex items-center justify-center overflow-hidden group-hover:border-[var(--accent)] transition">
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
            <span
              role="button"
              tabindex="0"
              onclick={(e) => {
                e.stopPropagation();
                onPlayAlbum(a.tracks);
              }}
              onkeydown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.stopPropagation();
                  e.preventDefault();
                  onPlayAlbum(a.tracks);
                }
              }}
              class="absolute bottom-2 right-2 w-9 h-9 rounded-full bg-[var(--accent)] text-white flex items-center justify-center shadow-lg shadow-black/40 opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 focus-visible:opacity-100 focus-visible:translate-y-0 transition"
              title="Play album"
            >
              <Play size={15} fill="currentColor" class="ml-0.5" />
            </span>
          </div>
          <div class="text-xs font-medium truncate">{a.album}</div>
          <div class="text-[11px] text-[var(--muted)] truncate">{a.artist}</div>
        </button>
        <button
          onclick={(e) => {
            e.stopPropagation();
            onToggleFavorite(a.key);
          }}
          class="absolute top-2 right-2 w-7 h-7 rounded-full bg-black/60 backdrop-blur flex items-center justify-center transition {favorites.includes(a.key)
            ? 'text-[var(--accent)] opacity-100'
            : 'text-white/70 opacity-0 group-hover:opacity-100 hover:text-white'}"
        >
          <Heart size={14} fill={favorites.includes(a.key) ? "currentColor" : "none"} />
        </button>
      </div>
    {/each}
  </div>
{/if}