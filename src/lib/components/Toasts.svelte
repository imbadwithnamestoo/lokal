<script lang="ts">
  import { fly } from "svelte/transition";
  import { toastState, dismissToast } from "../toast.svelte";
  import CircleCheck from "lucide-svelte/icons/circle-check";
  import Info from "lucide-svelte/icons/info";
  import TriangleAlert from "lucide-svelte/icons/triangle-alert";
  import X from "lucide-svelte/icons/x";
</script>

<div
  class="fixed right-4 bottom-24 z-[10000] flex flex-col gap-2 w-80 max-w-[calc(100vw-2rem)] pointer-events-none"
  aria-live="polite"
>
  {#each toastState.items as toast (toast.id)}
    <div
      transition:fly={{ y: 8, duration: 160 }}
      class="pointer-events-auto flex items-start gap-2.5 rounded-lg border bg-[var(--panel)] shadow-xl px-3 py-2.5 text-xs {toast.kind ===
      'error'
        ? 'border-red-400/40 text-red-400'
        : toast.kind === 'success'
          ? 'border-emerald-400/40 text-emerald-400'
          : 'border-[var(--border)] text-[var(--text)]'}"
      role={toast.kind === "error" ? "alert" : "status"}
    >
      <span class="mt-0.5 shrink-0">
        {#if toast.kind === "error"}
          <TriangleAlert size={14} />
        {:else if toast.kind === "success"}
          <CircleCheck size={14} />
        {:else}
          <Info size={14} />
        {/if}
      </span>
      <div class="flex-1 min-w-0 break-words leading-snug {toast.kind === 'info'
        ? 'text-[var(--text)]'
        : ''}">
        {toast.message}
      </div>
      <button
        onclick={() => dismissToast(toast.id)}
        class="shrink-0 opacity-60 hover:opacity-100 transition"
        title="Dismiss"
      >
        <X size={13} />
      </button>
    </div>
  {/each}
</div>
