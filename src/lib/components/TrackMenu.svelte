<script lang="ts">
  import MoreHorizontal from "lucide-svelte/icons/more-horizontal";

  let {
    trackId,
    open,
    onToggle,
    onClose,
    onPlay,
    onPlayNext,
    onAddToQueue,
    onGoToAlbum,
    onGoToArtist,
  }: {
    trackId: string;
    open: boolean;
    onToggle: (id: string) => void;
    onClose: () => void;
    onPlay: () => void;
    onPlayNext: () => void;
    onAddToQueue: () => void;
    onGoToAlbum: () => void;
    onGoToArtist: () => void;
  } = $props();

  let buttonEl: HTMLButtonElement | undefined = $state();
  let openUpward = $state(false);

  function handleToggle(e: MouseEvent) {
    e.stopPropagation();
    if (buttonEl) {
      const rect = buttonEl.getBoundingClientRect();
      const menuHeight = 210;
      const spaceBelow = window.innerHeight - rect.bottom;
      openUpward = spaceBelow < menuHeight;
    }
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
      class="absolute right-0 z-50 w-40 rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1 text-xs {openUpward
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

      <div class="my-1 border-t border-[var(--border)]"></div>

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