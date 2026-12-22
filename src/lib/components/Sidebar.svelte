<script lang="ts">
  import Library from "lucide-svelte/icons/library";
  import Users from "lucide-svelte/icons/users";
  import Disc3 from "lucide-svelte/icons/disc-3";
  import Music from "lucide-svelte/icons/music";

  let {
    trackCount = 0,
    active = $bindable("Library"),
    onNavigate,
  }: {
    trackCount?: number;
    active?: string;
    onNavigate: (view: string) => void;
  } = $props();

  const nav = [
    { label: "Library", icon: Library },
    { label: "Artists", icon: Users },
    { label: "Albums", icon: Disc3 },
    { label: "Tracks", icon: Music },
  ];
</script>

<aside class="w-56 bg-[var(--panel)] border-r border-[var(--border)] flex flex-col justify-between shrink-0">
  <div>
    <div class="flex items-center gap-2.5 px-4 py-4">
      <div class="w-7 h-7 rounded-md bg-[var(--accent)] flex items-center justify-center text-white font-bold text-sm">
        L
      </div>
      <div>
        <div class="text-sm font-semibold leading-tight">Lokal</div>
        <div class="text-[10px] text-[var(--muted)]">Local Music</div>
      </div>
    </div>

    <nav class="px-2 space-y-1 mt-2">
      {#each nav as item}
        <button
          onclick={() => {
            active = item.label;
            onNavigate(item.label);
          }}
          class="w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-colors {active === item.label
            ? 'bg-[var(--accent)]/20 text-[var(--accent)] font-medium'
            : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
        >
          <item.icon size={16} />
          {item.label}
        </button>
      {/each}
    </nav>
  </div>

  <div class="m-3 p-3 rounded-lg bg-[var(--bg)] border border-[var(--border)] text-xs">
    <div class="font-semibold text-[var(--text)]">{trackCount}</div>
    <div class="text-[var(--muted)] text-[10px] mt-0.5">Tracks indexed</div>
  </div>
</aside>