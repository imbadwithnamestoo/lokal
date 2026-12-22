<script lang="ts">
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import ArrowLeft from "lucide-svelte/icons/arrow-left";
  import ArrowRight from "lucide-svelte/icons/arrow-right";
  import Sidebar from "../lib/components/Sidebar.svelte";
  import NowPlaying from "../lib/components/NowPlaying.svelte";
  import PlayerBar from "../lib/components/PlayerBar.svelte";
  import SearchBar from "../lib/components/SearchBar.svelte";
  import QueuePanel from "../lib/components/QueuePanel.svelte";
  import LibraryView from "../lib/components/LibraryView.svelte";
  import AlbumsView from "../lib/components/AlbumsView.svelte";
  import ArtistsView from "../lib/components/ArtistsView.svelte";
  import TracksView from "../lib/components/TracksView.svelte";
  import type { Track } from "../lib/types";

  type NavState = {
    view: string;
    album: string | null;
    artist: string | null;
  };

  let tracks = $state<Track[]>([]);
  let selected = $state<Track | null>(null);
  let queue = $state<Track[]>([]);
  let originalQueue = $state<Track[]>([]);
  let queueIndex = $state(-1);
  let queueOpen = $state(false);
  let playing = $state(false);
  let shuffle = $state(false);
  let repeat = $state<"off" | "all" | "one">("off");
  let filter = $state<"All" | "Hi-Res">("All");
  let searching = $state(false);
  let query = $state("");
  let favorites = $state<string[]>([]);
  let openMenuTrackId = $state<string | null>(null);
  let musicDir = $state("");

  let view = $state("Library");
  let selectedAlbum = $state<string | null>(null);
  let selectedArtist = $state<string | null>(null);

  let history = $state<NavState[]>([{ view: "Library", album: null, artist: null }]);
  let historyIndex = $state(0);

  function pushHistory(next: NavState) {
    const trimmed = history.slice(0, historyIndex + 1);
    trimmed.push(next);
    history = trimmed;
    historyIndex = trimmed.length - 1;
    applyNav(next);
  }

  function applyNav(state: NavState) {
    view = state.view;
    selectedAlbum = state.album;
    selectedArtist = state.artist;
  }

  function goBack() {
    if (historyIndex > 0) {
      historyIndex--;
      applyNav(history[historyIndex]);
    }
  }

  function goForward() {
    if (historyIndex < history.length - 1) {
      historyIndex++;
      applyNav(history[historyIndex]);
    }
  }

  onMount(async () => {
    try {
      const saved = localStorage.getItem("lokal_fav_albums");
      if (saved) favorites = JSON.parse(saved);
    } catch {}

    const savedDir = await invoke<string | null>("get_music_dir");
    if (savedDir) {
      musicDir = savedDir;
    } else {
      musicDir = await invoke<string>("get_default_music_dir");
    }

    searching = true;
    try {
      const cached = await invoke<Track[] | null>("load_library");
      if (cached && cached.length > 0) {
        tracks = cached;
      } else if (musicDir) {
        tracks = await invoke<Track[]>("scan_library", { root: musicDir });
      }
    } catch (e) {
      console.error("Initial load failed:", e);
    } finally {
      searching = false;
    }
  });

  async function applyMusicDir() {
    const dir = musicDir.trim();
    if (!dir) return;
    await invoke("set_music_dir", { dir });
    await scanLibrary();
  }

  async function scanLibrary() {
    if (!musicDir) return;
    searching = true;
    try {
      tracks = await invoke<Track[]>("scan_library", { root: musicDir });
    } catch (e) {
      console.error("Scan failed:", e);
    } finally {
      searching = false;
    }
  }

  function toggleMenu(id: string) {
    openMenuTrackId = openMenuTrackId === id ? null : id;
  }

  function closeMenu() {
    openMenuTrackId = null;
  }

  function toggleFavorite(albumKey: string) {
    if (favorites.includes(albumKey)) {
      favorites = favorites.filter((k) => k !== albumKey);
    } else {
      favorites = [...favorites, albumKey];
    }
    localStorage.setItem("lokal_fav_albums", JSON.stringify(favorites));
  }

  function shuffleArray<T>(arr: T[]): T[] {
    const copy = [...arr];
    for (let i = copy.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [copy[i], copy[j]] = [copy[j], copy[i]];
    }
    return copy;
  }

  function setQueue(list: Track[], currentTrack: Track) {
    originalQueue = [...list];
    if (shuffle) {
      const rest = list.filter((t) => t.id !== currentTrack.id);
      queue = [currentTrack, ...shuffleArray(rest)];
      queueIndex = 0;
    } else {
      queue = [...list];
      queueIndex = queue.findIndex((t) => t.id === currentTrack.id);
    }
  }

  function toggleShuffle() {
    shuffle = !shuffle;
    if (!selected) return;

    const base = originalQueue.length > 1 ? originalQueue : tracks;

    if (shuffle) {
      const rest = base.filter((t) => t.id !== selected.id);
      queue = [selected, ...shuffleArray(rest)];
      queueIndex = 0;
    } else {
      queue = [...base];
      queueIndex = queue.findIndex((t) => t.id === selected.id);
      if (queueIndex < 0) queueIndex = 0;
    }
  }

  async function playSingle(track: Track) {
    selected = track;
    queue = [track];
    originalQueue = [track];
    queueIndex = 0;
    try {
      await invoke("play_track", { path: track.path });
      playing = true;
    } catch (e) {
      console.error("Playback failed:", e);
      playing = false;
    }
  }

  async function selectTrack(track: Track, sourceList: Track[] = tracks, autoplay = true) {
    selected = track;
    setQueue(sourceList, track);
    if (!autoplay) return;
    try {
      await invoke("play_track", { path: track.path });
      playing = true;
    } catch (e) {
      console.error("Playback failed:", e);
      playing = false;
    }
  }

  async function playAlbum(albumTracks: Track[]) {
    if (albumTracks.length === 0) return;
    shuffle = false;
    queue = [...albumTracks];
    originalQueue = [...albumTracks];
    queueIndex = 0;
    selected = queue[0];
    try {
      await invoke("play_track", { path: queue[0].path });
      playing = true;
    } catch (e) {
      console.error("Playback failed:", e);
      playing = false;
    }
  }

  async function shuffleAlbum(albumTracks: Track[]) {
    if (albumTracks.length === 0) return;
    const shuffled = shuffleArray(albumTracks);
    shuffle = true;
    queue = [...shuffled];
    originalQueue = [...albumTracks];
    queueIndex = 0;
    selected = queue[0];
    try {
      await invoke("play_track", { path: queue[0].path });
      playing = true;
    } catch (e) {
      console.error("Playback failed:", e);
      playing = false;
    }
  }

  async function playArtist(artistTracksList: Track[]) {
    await playAlbum(artistTracksList);
  }

  async function shuffleArtist(artistTracksList: Track[]) {
    await shuffleAlbum(artistTracksList);
  }

  async function playAll(list: Track[]) {
    await playAlbum(list);
  }

  async function shuffleAll(list: Track[]) {
    await shuffleAlbum(list);
  }

  function playNextQueueItem() {
    if (queue.length === 0) {
      playing = false;
      return;
    }
    if (queueIndex < queue.length - 1) {
      playQueueIndex(queueIndex + 1);
    } else if (repeat === "all") {
      playQueueIndex(0);
    } else {
      playing = false;
    }
  }

  function playPrevQueueItem() {
    if (queueIndex > 0) {
      playQueueIndex(queueIndex - 1);
    } else if (repeat === "all" && queue.length > 0) {
      playQueueIndex(queue.length - 1);
    }
  }

  function playQueueIndex(index: number) {
    if (index < 0 || index >= queue.length) return;
    queueIndex = index;
    selected = queue[index];
    invoke("play_track", { path: queue[index].path })
      .then(() => (playing = true))
      .catch(() => (playing = false));
  }

  function insertPlayNext(track: Track) {
    const insertAt = queueIndex >= 0 ? queueIndex + 1 : queue.length;
    const next = [...queue];
    next.splice(insertAt, 0, track);
    queue = next;
    originalQueue = [...originalQueue, track];
  }

  function appendToQueue(track: Track) {
    queue = [...queue, track];
    originalQueue = [...originalQueue, track];
  }

  function removeFromQueue(index: number) {
    if (index <= queueIndex) return;
    const removed = queue[index];
    queue = queue.filter((_, i) => i !== index);
    originalQueue = originalQueue.filter((t) => t.id !== removed.id);
  }

  function moveInQueue(index: number, dir: -1 | 1) {
    const target = index + dir;
    if (index <= queueIndex || target <= queueIndex || target >= queue.length) return;
    const next = [...queue];
    [next[index], next[target]] = [next[target], next[index]];
    queue = next;
  }

  function clearQueue() {
    if (selected) {
      queue = [selected];
      originalQueue = [selected];
      queueIndex = 0;
    } else {
      queue = [];
      originalQueue = [];
      queueIndex = -1;
    }
  }

  function goToAlbum(track: Track) {
    pushHistory({
      view: "Albums",
      album: `${track.artist}::${track.album}`,
      artist: null,
    });
  }

  function goToArtist(track: Track) {
    pushHistory({
      view: "Artists",
      album: null,
      artist: track.artist,
    });
  }

  function openAlbum(key: string) {
    pushHistory({ view: "Albums", album: key, artist: null });
  }

  function navigate(v: string) {
    pushHistory({ view: v, album: null, artist: null });
  }

  function setAlbumSelection(key: string | null) {
    if (key) {
      pushHistory({ view: "Albums", album: key, artist: null });
    } else {
      applyNav({ view: "Albums", album: null, artist: null });
    }
  }

  function setArtistSelection(artist: string | null) {
    if (artist) {
      pushHistory({ view: "Artists", album: null, artist });
    } else {
      applyNav({ view: "Artists", album: null, artist: null });
    }
  }

  async function togglePlay() {
    if (!selected) return;
    try {
      const paused = await invoke<boolean>("toggle_pause");
      playing = !paused;
    } catch {}
  }

  async function seekRelative(delta: number) {
    if (!selected) return;
    try {
      const pos = await invoke<number>("get_position");
      const target = Math.max(0, Math.min(selected.duration_secs, Math.floor(pos + delta)));
      await invoke("seek_audio", { secs: target });
    } catch {}
  }

  async function handleKeydown(e: KeyboardEvent) {
    const tag = (e.target as HTMLElement)?.tagName;
    const isTyping = tag === "INPUT" || tag === "TEXTAREA";

    if (e.key === "Escape") {
      closeMenu();
      if (isTyping) (e.target as HTMLElement).blur();
      return;
    }

    if (isTyping) return;

    if (e.code === "Space") {
      e.preventDefault();
      await togglePlay();
    } else if (e.key === "ArrowRight" && !e.ctrlKey) {
      e.preventDefault();
      await seekRelative(5);
    } else if (e.key === "ArrowLeft" && !e.ctrlKey) {
      e.preventDefault();
      await seekRelative(-5);
    } else if (e.key === "ArrowRight" && e.ctrlKey) {
      e.preventDefault();
      playNextQueueItem();
    } else if (e.key === "ArrowLeft" && e.ctrlKey) {
      e.preventDefault();
      playPrevQueueItem();
    }
  }

  let displayed = $derived.by(() => {
    const q = query.trim().toLowerCase();
    let list =
      filter === "All"
        ? tracks
        : tracks.filter((t) => (t.sample_rate_hz ?? 0) >= 96000 || (t.bit_depth ?? 0) >= 24);
    if (!q) return list;
    return list.filter(
      (t) =>
        t.title.toLowerCase().includes(q) ||
        t.artist.toLowerCase().includes(q) ||
        t.album.toLowerCase().includes(q)
    );
  });

  let albums = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const map = new Map<
      string,
      { key: string; album: string; artist: string; cover: Track | null; tracks: Track[] }
    >();
    for (const t of tracks) {
      if (q && !(t.album.toLowerCase().includes(q) || t.artist.toLowerCase().includes(q))) continue;
      const key = `${t.artist}::${t.album}`;
      if (!map.has(key)) {
        map.set(key, { key, album: t.album, artist: t.artist, cover: t, tracks: [] });
      }
      const entry = map.get(key)!;
      if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
      entry.tracks.push(t);
    }
    for (const entry of map.values()) {
      entry.tracks.sort((a, b) => (a.track_number ?? 9999) - (b.track_number ?? 9999));
    }
    return Array.from(map.values()).sort((a, b) => a.album.localeCompare(b.album));
  });

  let allAlbums = $derived.by(() => {
    const map = new Map<
      string,
      { key: string; album: string; artist: string; cover: Track | null; tracks: Track[] }
    >();
    for (const t of tracks) {
      const key = `${t.artist}::${t.album}`;
      if (!map.has(key)) {
        map.set(key, { key, album: t.album, artist: t.artist, cover: t, tracks: [] });
      }
      const entry = map.get(key)!;
      if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
      entry.tracks.push(t);
    }
    for (const entry of map.values()) {
      entry.tracks.sort((a, b) => (a.track_number ?? 9999) - (b.track_number ?? 9999));
    }
    return Array.from(map.values()).sort((a, b) => a.album.localeCompare(b.album));
  });

  let favoriteAlbums = $derived.by(() => {
    const map = new Map(allAlbums.map((a) => [a.key, a]));
    return favorites.map((k) => map.get(k)).filter((a): a is NonNullable<typeof a> => Boolean(a));
  });

  let artists = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const map = new Map<string, { artist: string; cover: Track | null; trackCount: number }>();
    for (const t of tracks) {
      if (q && !t.artist.toLowerCase().includes(q)) continue;
      if (!map.has(t.artist)) {
        map.set(t.artist, { artist: t.artist, cover: t, trackCount: 0 });
      }
      const entry = map.get(t.artist)!;
      if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
      entry.trackCount++;
    }
    return Array.from(map.values()).sort((a, b) => a.artist.localeCompare(b.artist));
  });

  let artistTracks = $derived(
    selectedArtist ? tracks.filter((t) => t.artist === selectedArtist) : []
  );

  let artistAlbums = $derived(
    selectedArtist ? allAlbums.filter((a) => a.artist === selectedArtist) : []
  );

  function coverUrl(track: Track | null): string | null {
    if (!track?.cover_path) return null;
    return convertFileSrc(track.cover_path);
  }
</script>

<svelte:window onclick={() => closeMenu()} onkeydown={handleKeydown} />

<div class="h-screen flex flex-col bg-[var(--bg)]">
  <div class="flex-1 flex min-h-0">
    <Sidebar trackCount={tracks.length} active={view} onNavigate={navigate} />

    <main class="flex-1 flex flex-col min-w-0 overflow-y-auto">
      <header class="h-14 border-b border-[var(--border)] px-6 flex items-center gap-3 shrink-0">
        <div class="flex items-center gap-1">
          <button
            onclick={goBack}
            disabled={historyIndex <= 0}
            class="w-7 h-7 rounded-md flex items-center justify-center transition {historyIndex <= 0
              ? 'text-[var(--muted)]/30 cursor-default'
              : 'text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)]'}"
            title="Back"
          >
            <ArrowLeft size={16} />
          </button>
          <button
            onclick={goForward}
            disabled={historyIndex >= history.length - 1}
            class="w-7 h-7 rounded-md flex items-center justify-center transition {historyIndex >= history.length - 1
              ? 'text-[var(--muted)]/30 cursor-default'
              : 'text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)]'}"
            title="Forward"
          >
            <ArrowRight size={16} />
          </button>
        </div>
        <SearchBar bind:value={query} />
        <div class="ml-auto flex items-center gap-2">
          <input
            type="text"
            bind:value={musicDir}
            onkeydown={(e) => {
              if (e.key === "Enter") applyMusicDir();
            }}
            class="w-52 bg-[var(--panel)] border border-[var(--border)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)]"
            placeholder="/path/to/music"
            title="Music folder path (press Enter to apply)"
          />
          <button
            onclick={scanLibrary}
            class="px-3 py-1.5 rounded-lg bg-[var(--panel)] border border-[var(--border)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition"
          >
            {searching ? "Scanning..." : "Rescan"}
          </button>
        </div>
      </header>

      <div class="p-6 space-y-8">
        {#if tracks.length === 0 && !searching}
          <div class="text-sm text-[var(--muted)]">
            No tracks found in <code>{musicDir}</code>.
          </div>
        {/if}

        {#if view === "Library"}
          <LibraryView
            {tracks}
            {displayed}
            {favoriteAlbums}
            selectedId={selected?.id ?? null}
            {openMenuTrackId}
            bind:filter
            {coverUrl}
            onOpenAlbum={openAlbum}
            onGoToAlbums={() => navigate("Albums")}
            onRowClick={(t) => selectTrack(t, displayed)}
            onToggleMenu={toggleMenu}
            onCloseMenu={closeMenu}
            onPlay={playSingle}
            onPlayNext={insertPlayNext}
            onAddToQueue={appendToQueue}
            onGoToAlbum={goToAlbum}
            onGoToArtist={goToArtist}
          />
        {/if}

        {#if view === "Albums"}
          <AlbumsView
            {albums}
            selectedAlbum={selectedAlbum}
            onSelectAlbum={setAlbumSelection}
            {favorites}
            selectedId={selected?.id ?? null}
            {openMenuTrackId}
            {coverUrl}
            onToggleFavorite={toggleFavorite}
            onPlayAlbum={playAlbum}
            onShuffleAlbum={shuffleAlbum}
            onRowClick={(t) => {
              const alb = albums.find((a) => a.key === selectedAlbum);
              selectTrack(t, alb?.tracks ?? [t]);
            }}
            onToggleMenu={toggleMenu}
            onCloseMenu={closeMenu}
            onPlay={playSingle}
            onPlayNext={insertPlayNext}
            onAddToQueue={appendToQueue}
            onGoToAlbum={goToAlbum}
            onGoToArtist={goToArtist}
          />
        {/if}

        {#if view === "Artists"}
          <ArtistsView
            {artists}
            selectedArtist={selectedArtist}
            onSelectArtist={setArtistSelection}
            {artistAlbums}
            {artistTracks}
            {favorites}
            selectedId={selected?.id ?? null}
            {openMenuTrackId}
            {coverUrl}
            onOpenAlbum={openAlbum}
            onToggleFavorite={toggleFavorite}
            onPlayArtist={playArtist}
            onShuffleArtist={shuffleArtist}
            onRowClick={(t) => selectTrack(t, artistTracks)}
            onToggleMenu={toggleMenu}
            onCloseMenu={closeMenu}
            onPlay={playSingle}
            onPlayNext={insertPlayNext}
            onAddToQueue={appendToQueue}
            onGoToAlbum={goToAlbum}
            onGoToArtist={goToArtist}
          />
        {/if}

        {#if view === "Tracks"}
          <TracksView
            {displayed}
            selectedId={selected?.id ?? null}
            {openMenuTrackId}
            bind:filter
            onPlayAll={playAll}
            onShuffleAll={shuffleAll}
            onRowClick={(t) => selectTrack(t, displayed)}
            onToggleMenu={toggleMenu}
            onCloseMenu={closeMenu}
            onPlay={playSingle}
            onPlayNext={insertPlayNext}
            onAddToQueue={appendToQueue}
            onGoToAlbum={goToAlbum}
            onGoToArtist={goToArtist}
          />
        {/if}
      </div>
    </main>

    {#if queueOpen}
      <QueuePanel
        bind:open={queueOpen}
        current={selected}
        {queue}
        {queueIndex}
        onSelect={playQueueIndex}
        onRemove={removeFromQueue}
        onMove={moveInQueue}
        onClear={clearQueue}
      />
    {:else}
      <NowPlaying
        track={selected}
        coverUrl={selected ? coverUrl(selected) : null}
        onGoToAlbum={goToAlbum}
        onGoToArtist={goToArtist}
      />
    {/if}
  </div>

  <PlayerBar
    track={selected}
    coverUrl={selected ? coverUrl(selected) : null}
    bind:playing
    bind:queueOpen
    bind:shuffle
    bind:repeat
    onToggleShuffle={toggleShuffle}
    onPrev={playPrevQueueItem}
    onNext={playNextQueueItem}
  />
</div>