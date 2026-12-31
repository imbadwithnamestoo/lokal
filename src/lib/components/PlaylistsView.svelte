<script lang="ts">
  import type { Track } from "../types";
  import TrackTable from "./TrackTable.svelte";
  import Play from "lucide-svelte/icons/play";
  import Shuffle from "lucide-svelte/icons/shuffle";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Pencil from "lucide-svelte/icons/pencil";
  import Check from "lucide-svelte/icons/check";
  import X from "lucide-svelte/icons/x";

  let {
    playlists,
    selectedPlaylistId,
    playlistTracks,
    selectedId,
    playing = false,
    openMenuTrackId,
    pickedIds = [],
    anchorId = null,
    coverUrl,
    onSelectPlaylist,
    onPlayPlaylist,
    onShufflePlaylist,
    onRenamePlaylist,
    onDeletePlaylist,
    onRemoveFromPlaylist,
    onMovePlaylistTrack,
    onRemoveMissing,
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
    playlists: { id: string; name: string; track_ids: string[] }[];
    selectedPlaylistId: string | null;
    playlistTracks: Track[];
    selectedId: string | null;
    playing?: boolean;
    openMenuTrackId: string | null;
    pickedIds?: string[];
    anchorId?: string | null;
    coverUrl: (t: Track | null) => string | null;
    onSelectPlaylist: (id: string | null) => void;
    onPlayPlaylist: (tracks: Track[]) => void;
    onShufflePlaylist: (tracks: Track[]) => void;
    onRenamePlaylist: (id: string, name: string) => void;
    onDeletePlaylist: (id: string) => void;
    onRemoveFromPlaylist: (playlistId: string, trackId: string) => void;
    onMovePlaylistTrack: (
      playlistId: string,
      trackId: string,
      targetId: string,
      after: boolean
    ) => void;
    onRemoveMissing: (playlistId: string) => void;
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

  let editing = $state(false);
  let editName = $state("");
  let editInput: HTMLInputElement | undefined = $state();
  let confirmDeleteId = $state<string | null>(null);

  let entry = $derived(playlists.find((p) => p.id === selectedPlaylistId) ?? null);
  let missingCount = $derived(
    entry ? Math.max(0, entry.track_ids.length - playlistTracks.length) : 0
  );

  function startRename() {
    if (!entry) return;
    editName = entry.name;
    editing = true;
    requestAnimationFrame(() => editInput?.focus());
  }

  function commitRename() {
    if (!entry) return;
    const name = editName.trim();
    if (name && name !== entry.name) onRenamePlaylist(entry.id, name);
    editing = false;
  }

  function confirmDelete(id: string) {
    confirmDeleteId = id;
  }

  function doDelete(id: string) {
    confirmDeleteId = null;
    onDeletePlaylist(id);
    if (selectedPlaylistId === id) onSelectPlaylist(null);
  }
</script>

{#if selectedPlaylistId && entry}
  <button onclick={() => onSelectPlaylist(null)} class="text-xs text-[var(--muted)] hover:text-[var(--text)] mb-4">
    ← Back to Playlists
  </button>

  <div class="flex items-end justify-between gap-4 mb-6">
    <div class="min-w-0">
      <div class="text-[11px] uppercase tracking-wider text-[var(--muted)] mb-1">Playlist</div>
      {#if editing}
        <div class="flex items-center gap-2">
          <input
            bind:this={editInput}
            bind:value={editName}
            onkeydown={(e) => {
              if (e.key === "Enter") commitRename();
              if (e.key === "Escape") editing = false;
            }}
            class="bg-[var(--panel)] border border-[var(--accent)] rounded-lg px-2.5 py-1 text-xl font-bold outline-none max-w-md"
          />
          <button onclick={commitRename} class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--accent)] hover:bg-[var(--panel)]" title="Save">
            <Check size={16} />
          </button>
          <button onclick={() => (editing = false)} class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)]" title="Cancel">
            <X size={16} />
          </button>
        </div>
      {:else}
        <div class="flex items-center gap-3 min-w-0">
          <h1 class="text-2xl font-bold truncate">{entry.name}</h1>
          <button onclick={startRename} class="text-[var(--muted)] hover:text-[var(--text)] transition shrink-0" title="Rename">
            <Pencil size={16} />
          </button>
          {#if confirmDeleteId === entry.id}
            <div class="flex items-center gap-1 shrink-0">
              <span class="text-[11px] text-[var(--muted)]">Delete?</span>
              <button
                onclick={() => doDelete(entry.id)}
                class="px-2 py-0.5 rounded-md text-[11px] bg-red-500/20 text-red-400 hover:bg-red-500/30 transition"
              >
                Yes
              </button>
              <button
                onclick={() => (confirmDeleteId = null)}
                class="px-2 py-0.5 rounded-md text-[11px] text-[var(--muted)] hover:text-[var(--text)] transition"
              >
                No
              </button>
            </div>
          {:else}
            <button
              onclick={() => confirmDelete(entry.id)}
              class="text-[var(--muted)] hover:text-red-400 transition shrink-0"
              title="Delete playlist"
            >
              <Trash2 size={16} />
            </button>
          {/if}
        </div>
      {/if}
      <div class="text-sm text-[var(--muted)] mt-1">
        {playlistTracks.length} tracks{missingCount > 0
          ? ` · ${missingCount} unavailable`
          : ""}
      </div>
    </div>
    <div class="flex items-center gap-2 shrink-0">
      <button
        onclick={() => onPlayPlaylist(playlistTracks)}
        disabled={playlistTracks.length === 0}
        class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-40"
      >
        <Play size={14} fill="currentColor" />
        Play
      </button>
      <button
        onclick={() => onShufflePlaylist(playlistTracks)}
        disabled={playlistTracks.length === 0}
        class="flex items-center gap-2 px-4 py-2 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40"
      >
        <Shuffle size={14} />
        Shuffle
      </button>
    </div>
  </div>

  {#if missingCount > 0}
    <div
      class="mb-4 flex items-center justify-between gap-3 rounded-lg border border-amber-400/40 bg-amber-400/10 px-3 py-2 text-[11px] text-[var(--text)]"
    >
      <span>
        {missingCount} {missingCount === 1 ? "track is" : "tracks are"} no longer in your library.
      </span>
      <button
        onclick={() => entry && onRemoveMissing(entry.id)}
        class="px-2.5 py-1 rounded-md border border-amber-400/40 text-[11px] text-[var(--text)] hover:bg-amber-400/15 transition shrink-0"
      >
        Remove missing
      </button>
    </div>
  {/if}

  {#if playlistTracks.length === 0}
    <div class="text-xs text-[var(--muted)] bg-[var(--panel)] border border-[var(--border)] rounded-xl px-4 py-8 text-center">
      {missingCount > 0
        ? "All tracks in this playlist are no longer in your library."
        : "This playlist is empty. Add tracks from the ⋯ menu or right-click a track."}
    </div>
  {:else}
    <TrackTable
      tracks={playlistTracks}
      {selectedId}
      {playing}
      {openMenuTrackId}
      {pickedIds}
      {anchorId}
      showAlbum={false}
      showArtist={false}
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
      onRemoveFromPlaylist={(trackId) => onRemoveFromPlaylist(entry.id, trackId)}
      onReorder={(from, to) => {
        const moved = playlistTracks[from];
        const target = playlistTracks[to];
        if (moved && target) onMovePlaylistTrack(entry.id, moved.id, target.id, to > from);
      }}
      {onGoToAlbum}
      {onGoToArtist}
    {onEditMetadata}
    />
  {/if}
{:else}
  <h2 class="text-sm font-semibold mb-4">Playlists ({playlists.length})</h2>
  {#if playlists.length === 0}
    <div class="text-xs text-[var(--muted)] bg-[var(--panel)] border border-[var(--border)] rounded-xl px-4 py-8 text-center">
      No playlists yet. Create one from the + in the sidebar, or add a track to a new playlist from its ⋯ menu or right-click menu.
    </div>
  {:else}
    <div class="grid grid-cols-3 gap-4">
      {#each playlists as p}
        <div class="cv-card relative rounded-xl bg-[var(--panel)] border border-[var(--border)] p-4 hover:border-[var(--accent)] transition group">
          <button onclick={() => onSelectPlaylist(p.id)} class="w-full text-left">
            <div class="text-sm font-semibold truncate pr-8">{p.name}</div>
            <div class="text-[11px] text-[var(--muted)] mt-1">{p.track_ids.length} tracks</div>
          </button>
          {#if confirmDeleteId === p.id}
            <div class="absolute top-2 right-2 flex items-center gap-1">
              <button
                onclick={() => doDelete(p.id)}
                class="px-2 py-0.5 rounded-md text-[11px] bg-red-500/20 text-red-400 hover:bg-red-500/30 transition"
              >
                Yes
              </button>
              <button
                onclick={() => (confirmDeleteId = null)}
                class="px-2 py-0.5 rounded-md text-[11px] text-[var(--muted)] hover:text-[var(--text)] transition"
              >
                No
              </button>
            </div>
          {:else}
            <button
              onclick={() => confirmDelete(p.id)}
              class="absolute top-2 right-2 w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-red-400 hover:bg-[var(--bg)] opacity-0 group-hover:opacity-100 transition"
              title="Delete playlist"
            >
              <Trash2 size={14} />
            </button>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
{/if}