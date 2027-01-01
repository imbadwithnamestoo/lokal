<script lang="ts">
  import { onMount } from "svelte";
  import SlidersHorizontal from "lucide-svelte/icons/sliders-horizontal";
  import ChevronDown from "lucide-svelte/icons/chevron-down";
  import X from "lucide-svelte/icons/x";
  import {
    decadeLabel,
    parseSearchQuery,
    type DecadeOption,
    type GenreOption,
  } from "../libraryFilters";

  let {
    genreOptions = [],
    decadeOptions = [],
    selectedGenres = $bindable([]),
    selectedDecades = $bindable([]),
    query = "",
  }: {
    genreOptions?: GenreOption[];
    decadeOptions?: DecadeOption[];
    selectedGenres?: string[];
    selectedDecades?: number[];
    query?: string;
  } = $props();

  const STORAGE_KEY = "lokalmusic_browse_filters_expanded";

  let expanded = $state(false);
  let showAllGenres = $state(false);
  let parsedQuery = $derived(parseSearchQuery(query));

  onMount(() => {
    try {
      if (localStorage.getItem(STORAGE_KEY) === "1") expanded = true;
    } catch {}
  });

  let visibleGenres = $derived.by(() => {
    if (showAllGenres || genreOptions.length <= 10) return genreOptions;
    const list = genreOptions.slice(0, 10);
    const selectedKeys = new Set(selectedGenres.map((g) => g.toLowerCase()));
    for (const option of genreOptions) {
      if (selectedKeys.has(option.name.toLowerCase()) && !list.includes(option)) {
        list.push(option);
      }
    }
    return list;
  });

  let searchDateHint = $derived(
    [
      ...parsedQuery.decades.map((d) => decadeLabel(d)),
      ...parsedQuery.years.map((y) => String(y)),
    ].join(", ")
  );

  let hasActiveFilters = $derived(
    selectedGenres.length > 0 || selectedDecades.length > 0
  );
  let activeFilterCount = $derived(
    selectedGenres.length + selectedDecades.length
  );

  function toggleExpanded() {
    expanded = !expanded;
    try {
      localStorage.setItem(STORAGE_KEY, expanded ? "1" : "0");
    } catch {}
  }

  function isGenreSelected(name: string): boolean {
    const key = name.toLowerCase();
    return selectedGenres.some((g) => g.toLowerCase() === key);
  }

  function toggleGenre(name: string) {
    const key = name.toLowerCase();
    if (isGenreSelected(name)) {
      selectedGenres = selectedGenres.filter((g) => g.toLowerCase() !== key);
    } else {
      selectedGenres = [...selectedGenres, name];
    }
  }

  function removeGenre(name: string) {
    const key = name.toLowerCase();
    selectedGenres = selectedGenres.filter((g) => g.toLowerCase() !== key);
  }

  function isDecadeSelected(start: number): boolean {
    return selectedDecades.includes(start);
  }

  function toggleDecade(start: number) {
    if (isDecadeSelected(start)) {
      selectedDecades = selectedDecades.filter((d) => d !== start);
    } else {
      selectedDecades = [...selectedDecades, start].sort((a, b) => a - b);
    }
  }

  function removeDecade(start: number) {
    selectedDecades = selectedDecades.filter((d) => d !== start);
  }

  function clearFilters() {
    selectedGenres = [];
    selectedDecades = [];
  }
</script>

{#if genreOptions.length > 0 || decadeOptions.length > 0}
  <section class="rounded-xl border border-[var(--border)] bg-[var(--panel)] px-4 py-2.5">
    <div class="flex flex-wrap items-center gap-2 min-w-0">
      <button
        onclick={toggleExpanded}
        aria-expanded={expanded}
        class="flex items-center gap-1.5 rounded-md px-2 py-1 text-[11px] font-medium uppercase tracking-wider transition {expanded
          ? 'bg-[var(--accent)]/15 text-[var(--accent)]'
          : 'text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)]'}"
      >
        <SlidersHorizontal size={12} />
        Filters
        {#if activeFilterCount > 0}
          <span class="rounded-full bg-[var(--accent)] px-1.5 py-px text-[9px] font-semibold leading-none text-white tabular-nums">
            {activeFilterCount}
          </span>
        {/if}
        <ChevronDown
          size={13}
          class="transition-transform {expanded ? 'rotate-180' : ''}"
        />
      </button>

      {#if searchDateHint}
        <span class="rounded bg-[var(--accent)]/15 px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent)]">
          Search: {searchDateHint}
        </span>
      {/if}

      {#if !expanded && hasActiveFilters}
        <div class="flex flex-wrap items-center gap-1.5 min-w-0">
          {#each selectedGenres as g (g.toLowerCase())}
            <button
              onclick={() => removeGenre(g)}
              class="flex items-center gap-1 rounded-md bg-[var(--accent)]/15 px-2 py-0.5 text-[11px] text-[var(--accent)] hover:bg-[var(--accent)]/25 transition"
              title="Remove genre filter"
            >
              {g}
              <X size={10} />
            </button>
          {/each}
          {#each selectedDecades as d (d)}
            <button
              onclick={() => removeDecade(d)}
              class="flex items-center gap-1 rounded-md bg-[var(--accent)]/15 px-2 py-0.5 text-[11px] text-[var(--accent)] hover:bg-[var(--accent)]/25 transition"
              title="Remove decade filter"
            >
              {decadeLabel(d)}
              <X size={10} />
            </button>
          {/each}
        </div>
      {/if}

      {#if hasActiveFilters}
        <button
          onclick={clearFilters}
          class="ml-auto flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] text-[var(--muted)] hover:bg-[var(--panel-hover)] hover:text-[var(--text)] transition"
        >
          <X size={11} />
          Clear filters
        </button>
      {/if}
    </div>

    {#if expanded}
      <div class="mt-2 pt-2 border-t border-[var(--border)]/60 space-y-1">
        {#if genreOptions.length > 0}
          <div class="flex items-start gap-3 py-1">
            <span class="w-12 shrink-0 pt-1.5 text-[10px] font-medium uppercase tracking-wider text-[var(--muted)]">
              Genre
            </span>
            <div class="flex flex-wrap items-center gap-1.5 min-w-0">
              <button
                onclick={() => (selectedGenres = [])}
                class="px-2.5 py-1 rounded-md text-xs transition {selectedGenres.length === 0
                  ? 'bg-[var(--accent)] text-white font-medium'
                  : 'bg-[var(--bg)] border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
              >
                All
              </button>
              {#each visibleGenres as g (g.name.toLowerCase())}
                <button
                  onclick={() => toggleGenre(g.name)}
                  aria-pressed={isGenreSelected(g.name)}
                  class="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs transition {isGenreSelected(g.name)
                    ? 'bg-[var(--accent)] text-white font-medium'
                    : 'bg-[var(--bg)] border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
                >
                  <span class="max-w-40 truncate">{g.name}</span>
                  <span class="text-[10px] tabular-nums opacity-60">{g.count}</span>
                </button>
              {/each}
              {#if genreOptions.length > 10}
                <button
                  onclick={() => (showAllGenres = !showAllGenres)}
                  class="px-2 py-1 rounded-md text-[11px] text-[var(--accent)] hover:bg-[var(--accent)]/10 transition"
                >
                  {showAllGenres ? "Show less" : `Show all (${genreOptions.length})`}
                </button>
              {/if}
            </div>
          </div>
        {/if}

        {#if decadeOptions.length > 0}
          <div class="flex items-start gap-3 border-t border-[var(--border)]/60 pt-2">
            <span class="w-12 shrink-0 pt-1.5 text-[10px] font-medium uppercase tracking-wider text-[var(--muted)]">
              Decade
            </span>
            <div class="flex flex-wrap items-center gap-1.5 min-w-0">
              <button
                onclick={() => (selectedDecades = [])}
                class="px-2.5 py-1 rounded-md text-xs transition {selectedDecades.length === 0
                  ? 'bg-[var(--accent)] text-white font-medium'
                  : 'bg-[var(--bg)] border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
              >
                All
              </button>
              {#each decadeOptions as d (d.start)}
                <button
                  onclick={() => toggleDecade(d.start)}
                  aria-pressed={isDecadeSelected(d.start)}
                  class="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs transition {isDecadeSelected(d.start)
                    ? 'bg-[var(--accent)] text-white font-medium'
                    : 'bg-[var(--bg)] border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
                >
                  {d.label}
                  <span class="text-[10px] tabular-nums opacity-60">{d.count}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </section>
{/if}
