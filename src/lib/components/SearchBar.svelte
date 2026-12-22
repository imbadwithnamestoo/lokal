<script lang="ts">
  import Search from "lucide-svelte/icons/search";
  import X from "lucide-svelte/icons/x";

  let { value = $bindable("") }: { value?: string } = $props();
</script>

<div class="relative flex-1 max-w-md">
  <Search size={14} class="absolute left-3 top-1/2 -translate-y-1/2 text-[var(--muted)] pointer-events-none" />
  <input
    type="text"
    bind:value
    placeholder="Search library, artists, albums..."
    class="w-full bg-[var(--panel)] border border-[var(--border)] rounded-lg pl-8 pr-8 py-1.5 text-sm text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)]"
  />
  {#if value}
    <button
      onclick={() => (value = "")}
      class="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--muted)] hover:text-[var(--text)]"
    >
      <X size={13} />
    </button>
  {/if}
</div>