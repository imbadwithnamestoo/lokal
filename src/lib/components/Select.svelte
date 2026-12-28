<script lang="ts">
  import ChevronDown from "lucide-svelte/icons/chevron-down";
  import Check from "lucide-svelte/icons/check";

  let {
    value = "",
    options,
    onchange,
    disabled = false,
    ariaLabel = "Select option",
  }: {
    value?: string;
    options: { value: string; label: string }[];
    onchange: (value: string) => void;
    disabled?: boolean;
    ariaLabel?: string;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();

  let selected = $derived(options.find((o) => o.value === value) ?? options[0]);

  function choose(next: string) {
    open = false;
    if (next !== value) onchange(next);
  }

  $effect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        open = false;
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown, true);
    };
  });
</script>

<div bind:this={root} class="relative min-w-0">
  <button
    type="button"
    disabled={disabled}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-label={ariaLabel}
    onclick={() => {
      if (!disabled) open = !open;
    }}
    class="w-full flex items-center justify-between gap-2 bg-[var(--panel)] border border-[var(--border)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text)] outline-none transition hover:border-[var(--accent)]/60 focus-visible:border-[var(--accent)] disabled:opacity-50"
  >
    <span class="truncate">{selected?.label ?? "Select…"}</span>
    <ChevronDown
      size={13}
      class="shrink-0 text-[var(--muted)] transition-transform {open ? 'rotate-180' : ''}"
    />
  </button>

  {#if open}
    <div
      role="listbox"
      class="absolute left-0 right-0 z-50 mt-1 max-h-64 overflow-y-auto rounded-lg bg-[var(--panel)] border border-[var(--border)] shadow-xl py-1"
    >
      {#each options as option (option.value)}
        <button
          type="button"
          role="option"
          aria-selected={option.value === value}
          onclick={() => choose(option.value)}
          class="w-full flex items-center gap-2 text-left px-3 py-2 text-xs transition {option.value ===
          value
            ? 'text-[var(--accent)] bg-[var(--accent)]/10'
            : 'text-[var(--text)] hover:bg-[var(--panel-hover)]'}"
        >
          <span class="w-3.5 shrink-0 flex items-center justify-center">
            {#if option.value === value}
              <Check size={12} />
            {/if}
          </span>
          <span class="truncate">{option.label}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
