<script lang="ts">
  import MoreHorizontal from "lucide-svelte/icons/more-horizontal";
  import ChevronRight from "lucide-svelte/icons/chevron-right";

  let {
    trackId,
    open,
    playlists = [],
    onToggle,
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
    trackId: string;
    open: boolean;
    playlists?: { id: string; name: string }[];
    onToggle: (id: string) => void;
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

  let buttonEl: HTMLButtonElement | undefined = $state();
  let openUpward = $state(false);
  let submenuOpen = $state(false);

  function handleToggle(e: MouseEvent) {
    e.stopPropagation();
    if (buttonEl) {
      const rect = buttonEl.getBoundingClientRect();
      const menuHeight = 300;
      const spaceBelow = window.innerHeight - rect.bottom;
      openUpward = spaceBelow < menuHeight;
    }
    submenuOpen = false;
    onToggle(trackId);
  }
</script>

<div class="relative inline-block" onclick={(e) => e.stopPropagation()}>
  <button
    bind:this={buttonEl}
    onclick={handleToggle}
    class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--bg)] transition"
    title="More actions"
  >
    <MoreHorizontal size={15} />
  </button>

  {#if open}
    <div
      class="absolute right-0 z-50 w-44 rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1 text-xs {openUpward
        ? 'bottom-8'
        : 'top-8'}"
    >
      <button
        onclick={() => {
          onClose();
          onPlay();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Play now
      </button>
      <button
        onclick={() => {
          onClose();
          onPlayNext();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Play next
      </button>
      <button
        onclick={() => {
          onClose();
          onAddToQueue();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Add to queue
      </button>

      <div class="relative">
        <button
          onclick={(e) => {
            e.stopPropagation();
            submenuOpen = !submenuOpen;
          }}
          class="w-full flex items-center justify-between px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
        >
          Add to playlist
          <ChevronRight size={13} class="text-[var(--muted)]" />
        </button>
        {#if submenuOpen}
          <div
            class="absolute right-full top-0 mr-1 w-44 rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1 max-h-64 overflow-y-auto"
          >
            {#each playlists as p}
              <button
                onclick={() => {
                  onClose();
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
                onClose();
                onCreatePlaylistWith();
              }}
              class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)]"
            >
              New playlist…
            </button>
          </div>
        {/if}
      </div>

      <div class="my-1 border-t border-[var(--border)]"></div>

      <button
        onclick={() => {
          onClose();
          onEditMetadata();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--text)]"
      >
        Edit metadata…
      </button>

      {#if onRemoveFromPlaylist}
        <button
          onclick={() => {
            onClose();
            onRemoveFromPlaylist();
          }}
          class="w-full text-left px-3 py-2 hover:bg-red-500/10 text-red-400"
        >
          Remove from playlist
        </button>
      {/if}

      <button
        onclick={() => {
          onClose();
          onGoToAlbum();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)]"
      >
        Go to album
      </button>
      <button
        onclick={() => {
          onClose();
          onGoToArtist();
        }}
        class="w-full text-left px-3 py-2 hover:bg-[var(--panel-hover)] text-[var(--muted)] hover:text-[var(--text)]"
      >
        Go to artist
      </button>
    </div>
  {/if}
</div>