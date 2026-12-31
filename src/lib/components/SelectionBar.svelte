<script lang="ts">
  import Play from "lucide-svelte/icons/play";
  import ListPlus from "lucide-svelte/icons/list-plus";
  import ListMusic from "lucide-svelte/icons/list-music";
  import X from "lucide-svelte/icons/x";
  import ChevronRight from "lucide-svelte/icons/chevron-right";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import FileText from "lucide-svelte/icons/file-text";
  import Pencil from "lucide-svelte/icons/pencil";

  let {
    count,
    playlists = [],
    showRemove = false,
    fetchingLyrics = false,
    onPlay,
    onAddToQueue,
    onAddToPlaylist,
    onCreatePlaylistWith,
    onEditMetadata,
    onRemoveFromPlaylist,
    onFetchLyrics,
    onClear,
  }: {
    count: number;
    playlists?: { id: string; name: string }[];
    showRemove?: boolean;
    fetchingLyrics?: boolean;
    onPlay: () => void;
    onAddToQueue: () => void;
    onAddToPlaylist: (playlistId: string) => void;
    onCreatePlaylistWith: () => void;
    onEditMetadata?: () => void;
    onRemoveFromPlaylist?: () => void;
    onFetchLyrics?: () => void;
    onClear: () => void;
  } = $props();

  let playlistMenuOpen = $state(false);
</script>

{#if count > 0}
  <div
    class="flex items-center gap-2 px-6 py-2 border-t border-[var(--accent)]/20 bg-[var(--panel)] text-xs"
  >
    <button
      onclick={onClear}
      class="font-medium text-[var(--accent)] tabular-nums hover:brightness-110 transition"
      title="Clear selection (Esc)"
    >
      {count} selected
    </button>
    <span class="text-[10px] text-[var(--muted)] hidden lg:inline">
      Ctrl-click to toggle · Shift-click to range
    </span>
    <div class="flex-1"></div>
    <button
      onclick={onPlay}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-[var(--accent)] text-white hover:brightness-110 transition"
    >
      <Play size={13} fill="currentColor" />
      Play
    </button>
    <button
      onclick={onAddToQueue}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border border-[var(--border)] text-[var(--text)] hover:border-[var(--accent)] transition"
    >
      <ListPlus size={13} />
      Add to queue
    </button>
    <div class="relative">
      <button
        onclick={(e) => {
          e.stopPropagation();
          playlistMenuOpen = !playlistMenuOpen;
        }}
        class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border border-[var(--border)] text-[var(--text)] hover:border-[var(--accent)] transition"
      >
        <ListMusic size={13} />
        Add to playlist
        <ChevronRight size={12} class="text-[var(--muted)]" />
      </button>
      {#if playlistMenuOpen}
        <div
          class="absolute right-0 top-full mt-1 z-50 w-44 rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1 max-h-64 overflow-y-auto"
          onclick={(e) => e.stopPropagation()}
        >
          {#each playlists as p}
            <button
              onclick={() => {
                playlistMenuOpen = false;
                onAddToPlaylist(p.id);
              }}
              class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)] truncate"
            >
              {p.name}
            </button>
          {/each}
          {#if playlists.length > 0}
            <div class="my-1 border-t border-[var(--border)]"></div>
          {/if}
          <button
            onclick={() => {
              playlistMenuOpen = false;
              onCreatePlaylistWith();
            }}
            class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--accent)]"
          >
            New playlist…
          </button>
        </div>
      {/if}
    </div>
    {#if onEditMetadata}
      <button
        onclick={onEditMetadata}
        class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border border-[var(--border)] text-[var(--text)] hover:border-[var(--accent)] transition whitespace-nowrap"
      >
        <Pencil size={13} />
        Edit metadata
      </button>
    {/if}
    {#if onFetchLyrics}
      <button
        onclick={onFetchLyrics}
        disabled={fetchingLyrics}
        class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border border-[var(--border)] text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50"
      >
        <FileText size={13} />
        {fetchingLyrics ? "Fetching…" : "Fetch lyrics"}
      </button>
    {/if}
    {#if showRemove && onRemoveFromPlaylist}
      <button
        onclick={onRemoveFromPlaylist}
        class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border border-[var(--border)] text-[var(--muted)] hover:text-red-400 hover:border-red-400/50 transition"
      >
        <Trash2 size={13} />
        Remove
      </button>
    {/if}
    <button
      onclick={onClear}
      class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
      title="Clear selection (Esc)"
    >
      <X size={14} />
    </button>
  </div>
{/if}