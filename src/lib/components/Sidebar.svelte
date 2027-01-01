<script lang="ts">
  import { onMount } from "svelte";
  import Library from "lucide-svelte/icons/library";
  import Users from "lucide-svelte/icons/users";
  import Disc3 from "lucide-svelte/icons/disc-3";
  import Music from "lucide-svelte/icons/music";
  import Folder from "lucide-svelte/icons/folder";
  import ListMusic from "lucide-svelte/icons/list-music";
  import Plus from "lucide-svelte/icons/plus";
  import Tag from "lucide-svelte/icons/tag";
  import Calendar from "lucide-svelte/icons/calendar";
  import ChevronDown from "lucide-svelte/icons/chevron-down";
  import Clock from "lucide-svelte/icons/clock";
  import History from "lucide-svelte/icons/history";
  import TrendingUp from "lucide-svelte/icons/trending-up";
  import type { DecadeOption, GenreOption } from "../libraryFilters";

  let {
    trackCount = 0,
    musicDir = "",
    watching = false,
    playlists = [],
    genres = [],
    decades = [],
    active = $bindable("Library"),
    activePlaylistId = null,
    activeGenres = [],
    activeDecades = [],
    onNavigate,
    onOpenPlaylist,
    onCreatePlaylist,
    onSelectGenre,
    onSelectDecade,
  }: {
    trackCount?: number;
    musicDir?: string;
    watching?: boolean;
    playlists?: { id: string; name: string }[];
    genres?: GenreOption[];
    decades?: DecadeOption[];
    active?: string;
    activePlaylistId?: string | null;
    activeGenres?: string[];
    activeDecades?: number[];
    onNavigate: (view: string) => void;
    onOpenPlaylist: (id: string) => void;
    onCreatePlaylist: () => void;
    onSelectGenre: (genre: string) => void;
    onSelectDecade: (decade: number) => void;
  } = $props();

  const GENRES_KEY = "lokalmusic_sidebar_genres_expanded";
  const DECADES_KEY = "lokalmusic_sidebar_decades_expanded";

  let genresExpanded = $state(true);
  let decadesExpanded = $state(true);
  let showAllGenres = $state(false);
  let visibleGenres = $derived(showAllGenres ? genres : genres.slice(0, 8));
  let mainNavActive = $derived((label: string) =>
    active === label &&
    !activePlaylistId &&
    activeGenres.length === 0 &&
    activeDecades.length === 0
  );

  onMount(() => {
    try {
      if (localStorage.getItem(GENRES_KEY) === "0") genresExpanded = false;
      if (localStorage.getItem(DECADES_KEY) === "0") decadesExpanded = false;
    } catch {}
  });

  function toggleGenres() {
    genresExpanded = !genresExpanded;
    try {
      localStorage.setItem(GENRES_KEY, genresExpanded ? "1" : "0");
    } catch {}
  }

  function toggleDecades() {
    decadesExpanded = !decadesExpanded;
    try {
      localStorage.setItem(DECADES_KEY, decadesExpanded ? "1" : "0");
    } catch {}
  }

  function isGenreActive(name: string): boolean {
    const key = name.toLowerCase();
    return activeGenres.some((g) => g.toLowerCase() === key);
  }

  function isDecadeActive(start: number): boolean {
    return activeDecades.includes(start);
  }

  const nav = [
    { label: "Library", icon: Library },
    { label: "Artists", icon: Users },
    { label: "Albums", icon: Disc3 },
    { label: "Tracks", icon: Music },
  ];

  const recentNav = [
    { label: "Recently Added", icon: Clock },
    { label: "Recently Played", icon: History },
    { label: "Most Played", icon: TrendingUp },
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
        <div class="text-sm font-semibold leading-tight tracking-tight">Lokal Music</div>
        <div class="text-[10px] text-[var(--muted)] uppercase tracking-wider">Local Music Player</div>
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
          class="group w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-colors {mainNavActive(item.label)
            ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
            : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
        >
          <span
            class="flex items-center justify-center transition-colors {mainNavActive(item.label)
              ? 'text-[var(--accent)]'
              : 'text-[var(--muted)] group-hover:text-[var(--text)]'}"
          >
            <item.icon size={16} />
          </span>
          {item.label}
          {#if mainNavActive(item.label)}
            <span class="ml-auto w-1 h-1 rounded-full bg-[var(--accent)]"></span>
          {/if}
        </button>
      {/each}
    </nav>

    <nav class="px-3 pt-5 space-y-0.5">
      <div class="px-2 pb-2 text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
        History
      </div>
      {#each recentNav as item}
        <button
          onclick={() => {
            active = item.label;
            onNavigate(item.label);
          }}
          class="group w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-colors {mainNavActive(
            item.label
          )
            ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
            : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
        >
          <span
            class="flex items-center justify-center transition-colors {mainNavActive(
              item.label
            )
              ? 'text-[var(--accent)]'
              : 'text-[var(--muted)] group-hover:text-[var(--text)]'}"
          >
            <item.icon size={16} />
          </span>
          {item.label}
          {#if mainNavActive(item.label)}
            <span class="ml-auto w-1 h-1 rounded-full bg-[var(--accent)]"></span>
          {/if}
        </button>
      {/each}
    </nav>

    <nav class="px-3 pt-5 space-y-0.5">
      <div class="flex items-center justify-between px-2 pb-2">
        <span class="flex items-center gap-1.5 text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider">
          <ListMusic size={11} />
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

    {#if genres.length > 0}
      <nav class="px-3 pt-5 space-y-0.5">
        <button
          onclick={toggleGenres}
          aria-expanded={genresExpanded}
          class="group w-full flex items-center justify-between px-2 pb-2"
        >
          <span class="flex items-center gap-1.5 text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider group-hover:text-[var(--text)] transition-colors">
            <ChevronDown
              size={11}
              class="transition-transform {genresExpanded ? '' : '-rotate-90'}"
            />
            Genres
          </span>
          <Tag size={11} class="text-[var(--muted)]" />
        </button>
        {#if genresExpanded}
          {#each visibleGenres as g (g.name.toLowerCase())}
            <button
              onclick={() => onSelectGenre(g.name)}
              aria-pressed={isGenreActive(g.name)}
              class="group w-full flex items-center gap-3 px-3 py-1.5 rounded-lg text-sm transition-colors {isGenreActive(g.name)
                ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
                : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
            >
              <span class="truncate">{g.name}</span>
              <span class="ml-auto text-[10px] tabular-nums opacity-60 shrink-0">{g.count}</span>
            </button>
          {/each}
          {#if genres.length > 8}
            <button
              onclick={() => (showAllGenres = !showAllGenres)}
              class="w-full px-3 py-1.5 text-left text-[11px] text-[var(--accent)] hover:bg-[var(--panel-hover)] rounded-lg transition-colors"
            >
              {showAllGenres ? "Show less" : `Show all (${genres.length})`}
            </button>
          {/if}
        {/if}
      </nav>
    {/if}

    {#if decades.length > 0}
      <nav class="px-3 pt-5 space-y-0.5">
        <button
          onclick={toggleDecades}
          aria-expanded={decadesExpanded}
          class="group w-full flex items-center justify-between px-2 pb-2"
        >
          <span class="flex items-center gap-1.5 text-[10px] font-medium text-[var(--muted)] uppercase tracking-wider group-hover:text-[var(--text)] transition-colors">
            <ChevronDown
              size={11}
              class="transition-transform {decadesExpanded ? '' : '-rotate-90'}"
            />
            Decades
          </span>
          <Calendar size={11} class="text-[var(--muted)]" />
        </button>
        {#if decadesExpanded}
          {#each decades as d (d.start)}
            <button
              onclick={() => onSelectDecade(d.start)}
              aria-pressed={isDecadeActive(d.start)}
              class="group w-full flex items-center gap-3 px-3 py-1.5 rounded-lg text-sm transition-colors {isDecadeActive(d.start)
                ? 'bg-[var(--accent)]/15 text-[var(--accent)] font-medium'
                : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
            >
              <span class="truncate">{d.label}</span>
              <span class="ml-auto text-[10px] tabular-nums opacity-60 shrink-0">{d.count}</span>
            </button>
          {/each}
        {/if}
      </nav>
    {/if}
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
      {#if watching}
        <div class="mt-2 pt-2 border-t border-[var(--border)] flex items-center gap-1.5">
          <span class="w-1.5 h-1.5 rounded-full bg-[var(--accent)] shrink-0"></span>
          <span class="text-[10px] text-[var(--muted)]">Watching for changes</span>
        </div>
      {/if}
    </div>
  </div>
</aside>
