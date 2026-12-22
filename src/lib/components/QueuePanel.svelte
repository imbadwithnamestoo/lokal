<script lang="ts">
  import type { Track } from "../types";
  import { formatDuration } from "../mock";
  import X from "lucide-svelte/icons/x";
  import ArrowUp from "lucide-svelte/icons/arrow-up";
  import ArrowDown from "lucide-svelte/icons/arrow-down";
  import Trash2 from "lucide-svelte/icons/trash-2";

  let {
    open = $bindable(false),
    current,
    queue,
    queueIndex,
    onSelect,
    onRemove,
    onMove,
    onClear,
  }: {
    open?: boolean;
    current: Track | null;
    queue: Track[];
    queueIndex: number;
    onSelect: (index: number) => void;
    onRemove: (index: number) => void;
    onMove: (index: number, dir: -1 | 1) => void;
    onClear: () => void;
  } = $props();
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
                <div class="group flex items-center gap-2 p-2 rounded-lg hover:bg-[var(--panel-hover)] transition">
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
                  <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition">
                    <button
                      onclick={() => onMove(i, -1)}
                      disabled={i <= queueIndex + 1}
                      class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] disabled:opacity-20"
                      title="Move up"
                    >
                      <ArrowUp size={12} />
                    </button>
                    <button
                      onclick={() => onMove(i, 1)}
                      disabled={i >= queue.length - 1}
                      class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] disabled:opacity-20"
                      title="Move down"
                    >
                      <ArrowDown size={12} />
                    </button>
                    <button
                      onclick={() => onRemove(i)}
                      class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-red-400"
                      title="Remove"
                    >
                      <X size={12} />
                    </button>
                  </div>
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </aside>
{/if}