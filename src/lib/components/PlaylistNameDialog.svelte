<script lang="ts">
  let {
    open,
    title = "New Playlist",
    initial = "New Playlist",
    onCancel,
    onConfirm,
  }: {
    open: boolean;
    title?: string;
    initial?: string;
    onCancel: () => void;
    onConfirm: (name: string) => void;
  } = $props();

  let name = $state("");
  let input: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (open) {
      name = initial;
      requestAnimationFrame(() => {
        input?.focus();
        input?.select();
      });
    }
  });

  function submit() {
    const trimmed = name.trim();
    onConfirm(trimmed || "New Playlist");
  }
</script>

{#if open}
  <div
    class="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 backdrop-blur-sm"
    onclick={onCancel}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      class="w-80 rounded-xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl p-4"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === "Escape") onCancel();
        if (e.key === "Enter") submit();
        e.stopPropagation();
      }}
    >
      <div class="text-xs font-medium text-[var(--muted)] uppercase tracking-wider mb-2">
        {title}
      </div>
      <input
        bind:this={input}
        bind:value={name}
        class="w-full bg-[var(--bg)] border border-[var(--border)] rounded-lg px-3 py-2 text-sm text-[var(--text)] outline-none focus:border-[var(--accent)]"
        placeholder="Playlist name"
      />
      <div class="flex items-center justify-end gap-2 mt-4">
        <button
          onclick={onCancel}
          class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
        >
          Cancel
        </button>
        <button
          onclick={submit}
          class="px-3 py-1.5 rounded-lg text-xs font-medium bg-[var(--accent)] text-white hover:brightness-110 transition"
        >
          Create
        </button>
      </div>
    </div>
  </div>
{/if}