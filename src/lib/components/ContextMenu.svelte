<script lang="ts">
  import ChevronLeft from "lucide-svelte/icons/chevron-left";

  let {
    open,
    x,
    y,
    playlists = [],
    onClose,
    onPlay,
    onPlayNext,
    onAddToQueue,
    onAddToPlaylist,
    onCreatePlaylistWith,
    onRemoveFromPlaylist,
    onGoToAlbum,
    onGoToArtist,
    onEditMetadata,
  }: {
    open: boolean;
    x: number;
    y: number;
    playlists?: { id: string; name: string }[];
    onClose: () => void;
    onPlay: () => void;
    onPlayNext: () => void;
    onAddToQueue: () => void;
    onAddToPlaylist: (playlistId: string) => void;
    onCreatePlaylistWith: () => void;
    onRemoveFromPlaylist?: () => void;
    onGoToAlbum: () => void;
    onGoToArtist: () => void;
    onEditMetadata: () => void;
  } = $props();

  const WIDTH = 176;

  let mode = $state<"main" | "playlists">("main");

  let left = $derived(Math.min(x, (typeof window !== "undefined" ? window.innerWidth : 1280) - WIDTH - 8));
  let height = $derived(onRemoveFromPlaylist ? 308 : 272);
  let top = $derived(Math.min(y, (typeof window !== "undefined" ? window.innerHeight : 800) - height - 8));

  $effect(() => {
    if (!open) mode = "main";
  });
</script>

{#if open}
  <div
    role="menu"
    tabindex="-1"
    class="fixed z-50 w-44 rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1 text-xs"
    style="left: {left}px; top: {top}px;"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#if mode === "main"}
      <button
        onclick={() => {
          onPlay();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Play now
      </button>
      <button
        onclick={() => {
          onPlayNext();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Play next
      </button>
      <button
        onclick={() => {
          onAddToQueue();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Add to queue
      </button>

      <div class="my-1 border-t border-[var(--border)]"></div>

      <button
        onclick={(e) => {
          e.stopPropagation();
          mode = "playlists";
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Add to playlist →
      </button>

      {#if onRemoveFromPlaylist}
        <div class="my-1 border-t border-[var(--border)]"></div>
        <button
          onclick={() => {
            onRemoveFromPlaylist();
            onClose();
          }}
          class="w-full text-left px-3 py-2 hover:bg-red-500/10 text-red-400"
        >
          Remove from playlist
        </button>
      {/if}

      <div class="my-1 border-t border-[var(--border)]"></div>

      <button
        onclick={() => {
          onEditMetadata();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Edit metadata…
      </button>

      <button
        onclick={() => {
          onGoToAlbum();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)]"
      >
        Go to album
      </button>
      <button
        onclick={() => {
          onGoToArtist();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)]"
      >
        Go to artist
      </button>
    {:else}
      <button
        onclick={(e) => {
          e.stopPropagation();
          mode = "main";
        }}
        class="w-full flex items-center gap-1.5 px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)] border-b border-[var(--border)] mb-1"
      >
        <ChevronLeft size={13} />
        Back
      </button>
      {#if playlists.length === 0}
        <div class="px-3 py-2 text-[var(--muted)]">No playlists</div>
      {:else}
        <div class="max-h-56 overflow-y-auto">
          {#each playlists as p}
            <button
              onclick={() => {
                onAddToPlaylist(p.id);
                onClose();
              }}
              class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)] truncate"
            >
              {p.name}
            </button>
          {/each}
        </div>
      {/if}
      <div class="my-1 border-t border-[var(--border)]"></div>
      <button
        onclick={() => {
          onCreatePlaylistWith();
          onClose();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--accent)] hover:brightness-110"
      >
        New playlist…
      </button>
    {/if}
  </div>
{/if}