<script lang="ts">
  import Library from "lucide-svelte/icons/library";
  import Users from "lucide-svelte/icons/users";
  import Disc3 from "lucide-svelte/icons/disc-3";
  import Music from "lucide-svelte/icons/music";
  import Folder from "lucide-svelte/icons/folder";
  import ListMusic from "lucide-svelte/icons/list-music";
  import Plus from "lucide-svelte/icons/plus";

  let {
    trackCount = 0,
    musicDir = "",
    playlists = [],
    active = $bindable("Library"),
    activePlaylistId = null,
    onNavigate,
    onOpenPlaylist,
    onCreatePlaylist,
  }: {
    trackCount?: number;
    musicDir?: string;
    playlists?: { id: string; name: string }[];
    active?: string;
    activePlaylistId?: string | null;
    onNavigate: (view: string) => void;
    onOpenPlaylist: (id: string) => void;
    onCreatePlaylist: () => void;
  } = $props();

  const nav = [
    { label: "Library", icon: Library },
    { label: "Artists", icon: Users },
    { label: "Albums", icon: Disc3 },
    { label: "Tracks", icon: Music },
  ];

  let folderName = $derived(
    musicDir
      ? musicDir.replace(/\/+$/, "").split("/").filter(Boolean).pop() ?? musicDir
      : ""
  );
</script>

<aside class="w-56 bg-[var(--panel)] border-r border-[var(--border)] flex flex-col shrink-0">
  <div class="px-4 pt-5 pb-4 border-b border-[var(--border)]">
    <div class="flex items-center gap-2.5">
      <img
        src="/icon.png"
        alt=""
        class="w-12 h-12 shrink-0 object-contain drop-shadow-[0_4px_10px_color-mix(in_srgb,var(--accent)_30%,transparent)]"
      />
      <div class="min-w-0">
        <div class="text-sm font-semibold leading-tight tracking-tight">Lokal</div>
        <div class="text-[10px] text-[var(--muted)] uppercase tracking-wider">Local Music</div>
      </div>
    </div>
  </div>

  <div class="flex-1 overflow-y-auto">
    <nav class="px-3 pt-4 space-y-0.5">
      <div class="px-2 pb-2 text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
        Browse
      </div>
      {#each nav as item}
        <button
          onclick={() => {
            active = item.label;
            onNavigate(item.label);
          }}
          class="group w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-colors {active === item.label && !activePlaylistId
            ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
            : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
        >
          <span
            class="flex items-center justify-center transition-colors {active === item.label && !activePlaylistId
              ? 'text-[var(--accent)]'
              : 'text-[var(--muted)] group-hover:text-[var(--text)]'}"
          >
            <item.icon size={16} />
          </span>
          {item.label}
          {#if active === item.label && !activePlaylistId}
            <span class="ml-auto w-1 h-1 rounded-full bg-[var(--accent)]"></span>
          {/if}
        </button>
      {/each}
    </nav>

    <nav class="px-3 pt-5 space-y-0.5">
      <div class="flex items-center justify-between px-2 pb-2">
        <span class="text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
          Playlists
        </span>
        <button
          onclick={onCreatePlaylist}
          class="w-5 h-5 rounded flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
          title="New playlist"
        >
          <Plus size={13} />
        </button>
      </div>
      {#if playlists.length === 0}
        <div class="px-3 py-1.5 text-[11px] text-[var(--muted)]">No playlists yet</div>
      {:else}
        {#each playlists as p}
          <button
            onclick={() => onOpenPlaylist(p.id)}
            class="group w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-colors {activePlaylistId === p.id
              ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
              : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
          >
            <span
              class="flex items-center justify-center transition-colors {activePlaylistId === p.id
                ? 'text-[var(--accent)]'
                : 'text-[var(--muted)] group-hover:text-[var(--text)]'}"
            >
              <ListMusic size={15} />
            </span>
            <span class="truncate">{p.name}</span>
            {#if activePlaylistId === p.id}
              <span class="ml-auto w-1 h-1 rounded-full bg-[var(--accent)] shrink-0"></span>
            {/if}
          </button>
        {/each}
      {/if}
    </nav>
  </div>

  <div class="p-3">
    <div class="rounded-xl bg-[var(--bg)] border border-[var(--border)] p-3">
      <div class="flex items-baseline gap-1.5">
        <span class="text-lg font-semibold leading-none tabular-nums">{trackCount}</span>
        <span class="text-[10px] text-[var(--muted)] uppercase tracking-wider">Tracks</span>
      </div>
      {#if folderName}
        <div class="mt-2 pt-2 border-t border-[var(--border)] flex items-center gap-1.5 min-w-0">
          <Folder size={11} class="text-[var(--muted)] shrink-0" />
          <span class="text-[10px] text-[var(--muted)] truncate" title={musicDir}>{folderName}</span>
        </div>
      {/if}
    </div>
  </div>
</aside>