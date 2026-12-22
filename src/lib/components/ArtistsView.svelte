<script lang="ts">
  import type { Track } from "../types";
  import TrackTable from "./TrackTable.svelte";
  import Heart from "lucide-svelte/icons/heart";
  import Play from "lucide-svelte/icons/play";
  import Shuffle from "lucide-svelte/icons/shuffle";

  let {
    artists,
    selectedArtist,
    onSelectArtist,
    artistAlbums,
    artistTracks,
    favorites,
    selectedId,
    openMenuTrackId,
    coverUrl,
    onOpenAlbum,
    onToggleFavorite,
    onPlayArtist,
    onShuffleArtist,
    onRowClick,
    onToggleMenu,
    onCloseMenu,
    onPlay,
    onPlayNext,
    onAddToQueue,
    onGoToAlbum,
    onGoToArtist,
  }: {
    artists: any[];
    selectedArtist: string | null;
    onSelectArtist: (artist: string | null) => void;
    artistAlbums: any[];
    artistTracks: Track[];
    favorites: string[];
    selectedId: string | null;
    openMenuTrackId: string | null;
    coverUrl: (t: Track | null) => string | null;
    onOpenAlbum: (key: string) => void;
    onToggleFavorite: (key: string) => void;
    onPlayArtist: (tracks: Track[]) => void;
    onShuffleArtist: (tracks: Track[]) => void;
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

{#if selectedArtist}
  <button onclick={() => onSelectArtist(null)} class="text-xs text-[var(--muted)] hover:text-[var(--text)] mb-4">
    ← Back to Artists
  </button>
  <h1 class="text-2xl font-bold mb-1">{selectedArtist}</h1>
  <div class="text-sm text-[var(--muted)] mb-4">
    {artistAlbums.length} albums · {artistTracks.length} tracks
  </div>

  <div class="flex items-center gap-2 mb-6">
    <button
      onclick={() => onPlayArtist(artistTracks)}
      class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition"
    >
      <Play size={14} fill="currentColor" />
      Play
    </button>
    <button
      onclick={() => onShuffleArtist(artistTracks)}
      class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition"
    >
      <Shuffle size={14} />
      Shuffle
    </button>
  </div>

  {#if artistAlbums.length > 0}
    <section class="mb-8">
      <h2 class="text-sm font-semibold mb-3">Albums</h2>
      <div class="grid grid-cols-5 gap-5">
        {#each artistAlbums as a}
          <div class="text-left group relative">
            <button onclick={() => onOpenAlbum(a.key)} class="w-full text-left">
              <div class="aspect-square rounded-xl bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] mb-2 flex items-center justify-center overflow-hidden group-hover:border-[var(--accent)] transition">
                {#if coverUrl(a.cover)}
                  <img src={coverUrl(a.cover)} alt={a.album} class="w-full h-full object-cover" />
                {:else}
                  <span class="text-2xl opacity-30">♪</span>
                {/if}
              </div>
              <div class="text-xs font-medium truncate">{a.album}</div>
              <div class="text-[11px] text-[var(--muted)] truncate">{a.tracks.length} tracks</div>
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
    </section>
  {/if}

  <section>
    <h2 class="text-sm font-semibold mb-3">All Tracks</h2>
    <TrackTable
      tracks={artistTracks}
      {selectedId}
      {openMenuTrackId}
      showArtist={false}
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
{:else}
  <h2 class="text-sm font-semibold mb-4">Artists ({artists.length})</h2>
  <div class="grid grid-cols-5 gap-5">
    {#each artists as a}
      <button onclick={() => onSelectArtist(a.artist)} class="text-left group">
        <div class="aspect-square rounded-full bg-gradient-to-br from-zinc-800 to-zinc-950 border border-[var(--border)] mb-2 flex items-center justify-center overflow-hidden group-hover:border-[var(--accent)] transition">
          {#if coverUrl(a.cover)}
            <img src={coverUrl(a.cover)} alt={a.artist} class="w-full h-full object-cover" />
          {:else}
            <span class="text-2xl opacity-30">♪</span>
          {/if}
        </div>
        <div class="text-xs font-medium truncate text-center">{a.artist}</div>
        <div class="text-[11px] text-[var(--muted)] truncate text-center">{a.trackCount} tracks</div>
      </button>
    {/each}
  </div>
{/if}