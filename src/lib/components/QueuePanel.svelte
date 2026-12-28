<script lang="ts">
  import type { Track } from "../types";
  import { formatDuration } from "../mock";
  import X from "lucide-svelte/icons/x";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import GripVertical from "lucide-svelte/icons/grip-vertical";

  let {
    open = $bindable(false),
    current,
    queue,
    queueIndex,
    onSelect,
    onRemove,
    onReorder,
    onClear,
  }: {
    open?: boolean;
    current: Track | null;
    queue: Track[];
    queueIndex: number;
    onSelect: (index: number) => void;
    onRemove: (index: number) => void;
    onReorder: (fromIndex: number, toIndex: number) => void;
    onClear: () => void;
  } = $props();

  let dragIndex = $state<number | null>(null);
  let dropIndex = $state<number | null>(null);
  let dropAfter = $state(false);

  function onDragStart(e: DragEvent, index: number) {
    dragIndex = index;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", String(index));
    }
  }

  function onDragOver(e: DragEvent, index: number) {
    if (dragIndex === null) return;
    if (index <= queueIndex) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const after = e.clientY > rect.top + rect.height / 2;
    dropAfter = after;
    dropIndex = index;
  }

  function onDragLeave(index: number) {
    if (dropIndex === index) {
      dropIndex = null;
    }
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    if (dragIndex === null || dropIndex === null) {
      dragIndex = null;
      dropIndex = null;
      return;
    }
    const from = dragIndex;
    let to = dropAfter ? dropIndex + 1 : dropIndex;
    if (from < to) to -= 1;
    dragIndex = null;
    dropIndex = null;
    if (to !== from) onReorder(from, to);
  }

  function onDragEnd() {
    dragIndex = null;
    dropIndex = null;
  }
</script>

{#if open}
  <aside class="w-80 bg-[var(--panel)] border-l border-[var(--border)] flex flex-col shrink-0">
    <div class="h-14 px-4 border-b border-[var(--border)] flex items-center justify-between shrink-0">
      <div class="text-xs font-medium text-[var(--muted)] uppercase tracking-wider">Queue</div>
      <div class="flex items-center gap-2">
        <button
          onclick={onClear}
          class="text-[11px] text-[var(--muted)] hover:text-[var(--text)] flex items-center gap-1"
        >
          <Trash2 size={12} />
          Clear
        </button>
        <button
          onclick={() => (open = false)}
          class="text-[var(--muted)] hover:text-[var(--text)] p-1"
        >
          <X size={14} />
        </button>
      </div>
    </div>

    <div class="flex-1 overflow-y-auto p-3 space-y-4">
      {#if current}
        <div>
          <div class="text-[10px] uppercase tracking-wider text-[var(--muted)] mb-1.5 px-1">Now Playing</div>
          <div class="flex items-center gap-2.5 p-2 rounded-lg bg-[var(--accent)]/15 border border-[var(--accent)]/30">
            <div class="w-8 h-8 rounded bg-zinc-800 shrink-0 flex items-center justify-center text-xs opacity-50">♪</div>
            <div class="min-w-0 flex-1">
              <div class="text-xs font-medium truncate">{current.title}</div>
              <div class="text-[11px] text-[var(--muted)] truncate">{current.artist}</div>
            </div>
          </div>
        </div>
      {/if}

      <div>
        <div class="text-[10px] uppercase tracking-wider text-[var(--muted)] mb-1.5 px-1">
          Up Next ({Math.max(queue.length - queueIndex - 1, 0)})
        </div>

        {#if queue.length === 0}
          <div class="text-xs text-[var(--muted)] px-1">Queue is empty</div>
        {:else}
          <div class="space-y-1">
            {#each queue as track, i}
              {#if i > queueIndex}
                <div
                  class="group flex items-center gap-1.5 p-2 rounded-lg hover:bg-[var(--panel-hover)] transition relative {dragIndex === i
                    ? 'opacity-40'
                    : ''} {dropIndex === i
                    ? (dropAfter
                        ? 'after:absolute after:left-2 after:right-2 after:-bottom-0.5 after:h-0.5 after:rounded after:bg-[var(--accent)]'
                        : 'before:absolute before:left-2 before:right-2 before:-top-0.5 before:h-0.5 before:rounded before:bg-[var(--accent)]')
                    : ''}"
                  draggable="true"
                  ondragstart={(e) => onDragStart(e, i)}
                  ondragover={(e) => onDragOver(e, i)}
                  ondragleave={() => onDragLeave(i)}
                  ondrop={onDrop}
                  ondragend={onDragEnd}
                >
                  <span
                    class="text-[var(--muted)] hover:text-[var(--text)] cursor-grab active:cursor-grabbing shrink-0"
                    title="Drag to reorder"
                  >
                    <GripVertical size={13} />
                  </span>
                  <button
                    onclick={() => onSelect(i)}
                    class="flex-1 flex items-center gap-2 min-w-0 text-left"
                  >
                    <span class="text-[11px] text-[var(--muted)] w-4 shrink-0">{i - queueIndex}</span>
                    <div class="min-w-0 flex-1">
                      <div class="text-xs font-medium truncate">{track.title}</div>
                      <div class="text-[11px] text-[var(--muted)] truncate">{track.artist}</div>
                    </div>
                    <span class="text-[10px] text-[var(--muted)] shrink-0">
                      {formatDuration(track.duration_secs)}
                    </span>
                  </button>
                  <button
                    onclick={() => onRemove(i)}
                    class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-red-400 opacity-0 group-hover:opacity-100 transition shrink-0"
                    title="Remove"
                  >
                    <X size={12} />
                  </button>
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </aside>
{/if}