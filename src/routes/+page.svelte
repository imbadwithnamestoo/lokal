<script lang="ts">
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import ArrowLeft from "lucide-svelte/icons/arrow-left";
  import ArrowRight from "lucide-svelte/icons/arrow-right";
  import Settings from "lucide-svelte/icons/settings";
  import Sidebar from "../lib/components/Sidebar.svelte";
  import NowPlaying from "../lib/components/NowPlaying.svelte";
  import PlayerBar from "../lib/components/PlayerBar.svelte";
  import SearchBar from "../lib/components/SearchBar.svelte";
  import QueuePanel from "../lib/components/QueuePanel.svelte";
  import ContextMenu from "../lib/components/ContextMenu.svelte";
  import PlaylistNameDialog from "../lib/components/PlaylistNameDialog.svelte";
  import MetadataEditor from "../lib/components/MetadataEditor.svelte";
  import SettingsModal from "../lib/components/SettingsModal.svelte";
  import SelectionBar from "../lib/components/SelectionBar.svelte";
  import LyricsOverlay from "../lib/components/LyricsOverlay.svelte";
  import Toasts from "../lib/components/Toasts.svelte";
  import MiniPlayer from "../lib/components/MiniPlayer.svelte";
  import { notify, notifyError } from "../lib/toast.svelte";
  import LibraryView from "../lib/components/LibraryView.svelte";
  import AlbumsView from "../lib/components/AlbumsView.svelte";
  import ArtistsView from "../lib/components/ArtistsView.svelte";
  import TracksView from "../lib/components/TracksView.svelte";
  import PlaylistsView from "../lib/components/PlaylistsView.svelte";
  import type { Track } from "../lib/types";
  import {
    libraryState,
    loadFavorites,
    toggleFavorite,
    initMusicDir,
    loadOrScanLibrary,
    applyMusicDir,
    scanLibrary,
    displayedTracks,
    buildAlbums,
    buildArtists,
    favoriteAlbumsFrom,
  } from "../lib/library.svelte";
  import {
    playerState,
    toggleShuffle,
    playSingle,
    selectTrack,
    playAlbum,
    shuffleAlbum,
    playNextQueueItem,
    playPrevQueueItem,
    playQueueIndex,
    advanceGaplessTo,
    advanceAndPlay,
    insertPlayNext,
    appendToQueue,
    appendManyToQueue,
    removeFromQueue,
    reorderQueue,
    clearQueue,
    togglePlay,
    seekRelative,
  } from "../lib/player.svelte";
  import {
    settingsState,
    loadPreferences,
  } from "../lib/settings.svelte";
  import { exitMiniMode, toggleMiniMode } from "../lib/windowMode.svelte";
  import {
    persistPlaybackSession,
    restorePlaybackSession,
  } from "../lib/session.svelte";
  import {
    playlistState,
    loadPlaylistsFromDisk,
    createPlaylist,
    addToPlaylist,
    addManyToPlaylist,
    removeFromPlaylist,
    removeManyFromPlaylist,
    movePlaylistTrack,
    removeMissingFromPlaylist,
    renamePlaylist,
    deletePlaylist,
  } from "../lib/playlists.svelte";

  type NavState = {
    view: string;
    album: string | null;
    artist: string | null;
    playlist: string | null;
  };

  let openMenuTrackId = $state<string | null>(null);
  let contextMenu = $state<{ track: Track; x: number; y: number } | null>(null);
  let fading = $state(false);
  let settingsOpen = $state(false);
  let playlistDialogOpen = $state(false);
  let editingTrack = $state<Track | null>(null);
  let autoLyricsPath: string | null = null;
  let pendingPlaylistTrackId = $state<string | null>(null);
  let pickedIds = $state<string[]>([]);
  let anchorId = $state<string | null>(null);
  let fetchingLyrics = $state(false);
  let lyricsProgress = $state<{ done: number; total: number; title: string } | null>(null);

  let sessionReady = $state(false);
  let view = $state("Library");
  let selectedAlbum = $state<string | null>(null);
  let selectedArtist = $state<string | null>(null);
  let selectedPlaylist = $state<string | null>(null);

  let history = $state<NavState[]>([
    { view: "Library", album: null, artist: null, playlist: null },
  ]);
  let historyIndex = $state(0);

  let transitionKey = $derived(
    `${view}:${selectedAlbum ?? ""}:${selectedArtist ?? ""}:${selectedPlaylist ?? ""}`
  );

  $effect(() => {
    if (playerState.miniMode) settingsOpen = false;
  });

  $effect(() => {
    transitionKey;
    fading = true;
    pickedIds = [];
    anchorId = null;
    let cancelled = false;
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        if (!cancelled) fading = false;
      });
    });
    return () => {
      cancelled = true;
    };
  });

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
    selectedPlaylist = state.playlist;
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

  onMount(() => {
    let disposed = false;
    const cleanups: (() => void)[] = [];
    const addCleanup = (fn: () => void) => {
      if (disposed) fn();
      else cleanups.push(fn);
    };

    (async () => {
      loadFavorites();

      addCleanup(
        await listen("mpris:next", () => {
          playNextQueueItem();
        })
      );
      addCleanup(
        await listen("mpris:prev", () => {
          playPrevQueueItem();
        })
      );
      addCleanup(
        await listen<boolean>("mpris:playback", (e) => {
          playerState.playing = Boolean(e.payload);
        })
      );
      addCleanup(
        await listen<{ done: number; total: number; title: string }>(
          "lyrics:progress",
          (e) => {
            lyricsProgress = e.payload;
          }
        )
      );

      await loadPreferences();
      if (settingsState.outputDevice) {
        await invoke("set_output_device", { name: settingsState.outputDevice }).catch(() => {});
      }
      await initMusicDir();
      await loadPlaylistsFromDisk();
      await loadOrScanLibrary();
      await restorePlaybackSession(libraryState.tracks);
      sessionReady = true;

      const saveSession = () => {
        if (sessionReady) void persistPlaybackSession();
      };
      const onVisibilityChange = () => {
        if (document.visibilityState === "hidden") saveSession();
      };
      window.addEventListener("pagehide", saveSession);
      document.addEventListener("visibilitychange", onVisibilityChange);
      const sessionInterval = setInterval(saveSession, 3000);
      addCleanup(() => {
        window.removeEventListener("pagehide", saveSession);
        document.removeEventListener("visibilitychange", onVisibilityChange);
        clearInterval(sessionInterval);
      });
    })().catch((e) => {
      console.error("Startup failed:", e);
      notifyError("Startup failed", e);
    });

    return () => {
      disposed = true;
      for (const fn of cleanups) fn();
    };
  });

  $effect(() => {
    if (!sessionReady) return;
    // Track the session fields so any change persists promptly.
    const playing = playerState.playing;
    void playing;
    void persistPlaybackSession();
  });

  $effect(() => {
    const want = settingsState.autoFetchLyrics;
    const t = playerState.selected;
    if (!want) {
      autoLyricsPath = null;
      return;
    }
    if (!t) return;
    const path = t.path;
    if (autoLyricsPath === path) return;
    autoLyricsPath = path;
    const meta = {
      path,
      artist: t.artist,
      title: t.title,
      album: t.album,
      durationSecs: t.duration_secs,
    };
    void (async () => {
      try {
        const existing = await invoke<string | null>("load_lyrics", { path });
        if (existing && existing.trim().length > 0) return;
        const raw = await invoke<string | null>("fetch_lyrics", meta);
        if (raw) {
          window.dispatchEvent(
            new CustomEvent("lokal:lyrics-ready", { detail: { path, raw } })
          );
        }
      } catch {
        // Auto-fetch is best-effort; the user can still fetch manually.
      }
    })();
  });

  $effect(() => {
    const t = playerState.selected;
    if (!t) return;
    invoke("update_mpris_metadata", {
      title: t.title,
      artist: t.artist,
      album: t.album,
      durationSecs: t.duration_secs,
      coverPath: t.cover_path,
    }).catch(() => {});
  });

  function openPlaylistDialog(trackId: string | null = null) {
    pendingPlaylistTrackId = trackId;
    playlistDialogOpen = true;
  }

  function cancelPlaylistDialog() {
    playlistDialogOpen = false;
    pendingPlaylistTrackId = null;
  }

  async function confirmPlaylistDialog(name: string) {
    const trackId = pendingPlaylistTrackId;
    playlistDialogOpen = false;
    pendingPlaylistTrackId = null;
    const pl = await createPlaylist(name);
    if (trackId) {
      await addToPlaylist(trackId, pl.id);
    } else {
      pushHistory({ view: "Playlist", album: null, artist: null, playlist: pl.id });
    }
  }

  async function createPlaylistInteractive() {
    openPlaylistDialog(null);
  }

  async function createPlaylistWithTrack(trackId: string) {
    openPlaylistDialog(trackId);
  }

  let selectedPlaylistTracks = $derived.by(() => {
    if (!selectedPlaylist) return [] as Track[];
    const pl = playlistState.playlists.find((p) => p.id === selectedPlaylist);
    if (!pl) return [] as Track[];
    const byId = new Map(libraryState.tracks.map((t) => [t.id, t]));
    return pl.track_ids.map((id) => byId.get(id)).filter((t): t is Track => Boolean(t));
  });

  let pickedTracks = $derived.by(() => {
    if (pickedIds.length === 0) return [] as Track[];
    const byId = new Map(libraryState.tracks.map((t) => [t.id, t]));
    return pickedIds.map((id) => byId.get(id)).filter((t): t is Track => Boolean(t));
  });

  let nextTrackForPlayer = $derived.by(() => {
    const q = playerState.queue;
    const i = playerState.queueIndex;
    if (q.length === 0 || i < 0) return null;
    if (i < q.length - 1) return q[i + 1];
    if (playerState.repeat === "all") return q[0];
    return null;
  });

  function togglePick(trackId: string) {
    if (pickedIds.includes(trackId)) {
      pickedIds = pickedIds.filter((id) => id !== trackId);
    } else {
      pickedIds = [...pickedIds, trackId];
    }
    anchorId = trackId;
  }

  function pickRange(ids: string[]) {
    const merged = new Set([...pickedIds, ...ids]);
    pickedIds = Array.from(merged);
  }

  function clearPicks() {
    pickedIds = [];
    anchorId = null;
  }

  function bulkPlay() {
    const list = pickedTracks;
    if (list.length === 0) return;
    playAlbum(list);
    clearPicks();
  }

  function bulkAddToQueue() {
    const list = pickedTracks;
    if (list.length === 0) return;
    appendManyToQueue(list);
    clearPicks();
  }

  async function bulkAddToPlaylist(playlistId: string) {
    const ids = [...pickedIds];
    if (ids.length === 0) return;
    await addManyToPlaylist(ids, playlistId);
    clearPicks();
  }

  async function bulkRemoveFromPlaylist() {
    const ids = [...pickedIds];
    if (!selectedPlaylist || ids.length === 0) return;
    await removeManyFromPlaylist(selectedPlaylist, ids);
    clearPicks();
  }

  async function cleanMissingFromPlaylist(playlistId: string) {
    await removeMissingFromPlaylist(
      playlistId,
      libraryState.tracks.map((t) => t.id)
    );
  }

  async function removeTrackFromPlaylist(playlistId: string, trackId: string) {
    const track = libraryState.tracks.find((t) => t.id === trackId);
    await removeFromPlaylist(playlistId, trackId);
    if (track) notify(`Removed "${track.title}" from playlist`, "success");
  }

  async function bulkCreatePlaylist() {
    const ids = [...pickedIds];
    if (ids.length === 0) return;
    const pl = await createPlaylist("New Playlist");
    await addManyToPlaylist(ids, pl.id);
    clearPicks();
    pushHistory({ view: "Playlist", album: null, artist: null, playlist: pl.id });
  }

  async function runLyricsBatch(list: Track[]) {
    if (fetchingLyrics || list.length === 0) return;
    fetchingLyrics = true;
    lyricsProgress = { done: 0, total: list.length, title: list[0].title };
    try {
      await invoke("fetch_lyrics_batch", {
        tracks: list.map((t) => ({
          path: t.path,
          artist: t.artist,
          title: t.title,
          album: t.album,
          duration_secs: t.duration_secs,
        })),
      });
    } catch (e) {
      console.error("Lyrics batch failed:", e);
      notifyError("Lyrics fetch failed", e);
    } finally {
      fetchingLyrics = false;
      lyricsProgress = null;
    }
  }

  async function bulkFetchLyrics() {
    const list = pickedTracks;
    if (list.length === 0) return;
    await runLyricsBatch(list);
    clearPicks();
  }

  async function fetchLibraryLyrics() {
    await runLyricsBatch(libraryState.tracks);
  }

  function toggleMenu(id: string) {
    openMenuTrackId = openMenuTrackId === id ? null : id;
    contextMenu = null;
  }

  function openMetadataEditor(track: Track) {
    contextMenu = null;
    openMenuTrackId = null;
    editingTrack = track;
  }

  function handleMetadataSaved(updated: Track) {
    const replace = (t: Track) => (t.id === updated.id ? updated : t);
    libraryState.tracks = libraryState.tracks.map(replace);
    playerState.queue = playerState.queue.map(replace);
    playerState.originalQueue = playerState.originalQueue.map(replace);
    if (playerState.selected?.id === updated.id) {
      playerState.selected = updated;
    }
  }

  function closeMenu() {
    openMenuTrackId = null;
    contextMenu = null;
  }

  function openContextMenu(track: Track, x: number, y: number) {
    openMenuTrackId = null;
    contextMenu = { track, x, y };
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

  function goToAlbum(track: Track) {
    pushHistory({
      view: "Albums",
      album: `${track.artist}::${track.album}`,
      artist: null,
      playlist: null,
    });
  }

  function goToArtist(track: Track) {
    pushHistory({
      view: "Artists",
      album: null,
      artist: track.artist,
      playlist: null,
    });
  }

  function openAlbum(key: string) {
    pushHistory({ view: "Albums", album: key, artist: null, playlist: null });
  }

  function openPlaylist(id: string) {
    pushHistory({ view: "Playlist", album: null, artist: null, playlist: id });
  }

  function navigate(v: string) {
    pushHistory({ view: v, album: null, artist: null, playlist: null });
  }

  function setAlbumSelection(key: string | null) {
    if (key) {
      pushHistory({ view: "Albums", album: key, artist: null, playlist: null });
    } else {
      applyNav({ view: "Albums", album: null, artist: null, playlist: null });
    }
  }

  function setArtistSelection(artist: string | null) {
    if (artist) {
      pushHistory({ view: "Artists", album: null, artist, playlist: null });
    } else {
      applyNav({ view: "Artists", album: null, artist: null, playlist: null });
    }
  }

  function setPlaylistSelection(id: string | null) {
    if (id) {
      pushHistory({ view: "Playlist", album: null, artist: null, playlist: id });
    } else {
      applyNav({ view: "Playlist", album: null, artist: null, playlist: null });
    }
  }

  async function handleKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    const tag = target?.tagName;
    const isSeekSlider =
      target instanceof HTMLInputElement &&
      target.type === "range" &&
      target.dataset.seekSlider === "true";
    const isTyping =
      !isSeekSlider &&
      (tag === "INPUT" || tag === "TEXTAREA" || target?.isContentEditable === true);

    if (e.key === "Escape") {
      if (playerState.miniMode) {
        e.preventDefault();
        void exitMiniMode();
        return;
      }
      if (playerState.theaterLyrics) {
        playerState.theaterLyrics = false;
        return;
      }
      if (settingsOpen) {
        settingsOpen = false;
        return;
      }
      if (pickedIds.length > 0) {
        clearPicks();
      } else {
        closeMenu();
        if (isTyping || isSeekSlider) target?.blur();
      }
      return;
    }

    if (isTyping || settingsOpen) return;

    if (e.key === "m" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      void toggleMiniMode();
      return;
    }

    if (
      isSeekSlider &&
      (e.key === "Home" ||
        e.key === "End" ||
        e.key === "PageUp" ||
        e.key === "PageDown" ||
        e.key === "ArrowUp" ||
        e.key === "ArrowDown")
    ) {
      e.preventDefault();
      return;
    }

    if (e.key === "a" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const list = currentListTracks();
      pickedIds = list.map((t) => t.id);
      anchorId = list[0]?.id ?? null;
      return;
    }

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

  function matchesQuery(t: Track, q: string): boolean {
    return (
      t.title.toLowerCase().includes(q) ||
      t.artist.toLowerCase().includes(q) ||
      t.album.toLowerCase().includes(q)
    );
  }

  let displayed = $derived(displayedTracks());
  let albums = $derived(buildAlbums(true));
  let allAlbums = $derived(buildAlbums(false));
  let favoriteAlbums = $derived(favoriteAlbumsFrom(allAlbums));
  let artists = $derived(buildArtists());
  let artistTracks = $derived.by(() => {
    if (!selectedArtist) return [] as Track[];
    const q = libraryState.query.trim().toLowerCase();
    let list = libraryState.tracks.filter((t) => t.artist === selectedArtist);
    if (!q) return list;
    return list.filter((t) => matchesQuery(t, q));
  });
  let artistAlbums = $derived(
    selectedArtist ? allAlbums.filter((a) => a.artist === selectedArtist) : []
  );
  let selectedAlbumEntry = $derived.by(() => {
    if (!selectedAlbum) return null;
    const entry = allAlbums.find((a) => a.key === selectedAlbum);
    if (!entry) return null;
    const q = libraryState.query.trim().toLowerCase();
    const tracks = q ? entry.tracks.filter((t) => matchesQuery(t, q)) : entry.tracks;
    return { ...entry, tracks };
  });

  function currentListTracks(): Track[] {
    if (view === "Library" || view === "Tracks") return displayed;
    if (view === "Albums" && selectedAlbumEntry) return selectedAlbumEntry.tracks;
    if (view === "Artists" && selectedArtist) return artistTracks;
    if (view === "Playlist" && selectedPlaylist) return selectedPlaylistTracks;
    return [];
  }

  function coverUrl(track: Track | null): string | null {
    if (!track?.cover_path) return null;
    return convertFileSrc(track.cover_path);
  }
</script>

<svelte:window onclick={() => closeMenu()} onkeydown={handleKeydown} />

<div class="h-screen flex flex-col bg-[var(--bg)]" style={playerState.miniMode ? "display: none;" : ""}>
  <div class="flex-1 flex min-h-0">
    <Sidebar
      trackCount={libraryState.tracks.length}
      musicDir={libraryState.musicDir}
      playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
      active={view}
      activePlaylistId={view === "Playlist" ? selectedPlaylist : null}
      onNavigate={navigate}
      onOpenPlaylist={openPlaylist}
      onCreatePlaylist={createPlaylistInteractive}
    />

    <main class="flex-1 flex flex-col min-w-0 overflow-y-auto">
      <header class="sticky top-0 z-30 border-b border-[var(--border)] bg-[var(--bg)] shrink-0">
        <div class="h-14 px-6 flex items-center gap-3">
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
          <SearchBar bind:value={libraryState.query} />
          <div class="ml-auto flex items-center gap-2">
            {#if lyricsProgress}
              <div class="flex items-center gap-2 text-[11px] text-[var(--muted)]">
                <span class="tabular-nums">
                  Lyrics {lyricsProgress.done}/{lyricsProgress.total}
                </span>
                <div class="w-24 h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                  <div
                    class="h-full bg-[var(--accent)] transition-all"
                    style="width: {lyricsProgress.total > 0
                      ? Math.round((lyricsProgress.done / lyricsProgress.total) * 100)
                      : 0}%"
                  ></div>
                </div>
              </div>
            {/if}
            <button
              onclick={() => (settingsOpen = true)}
              class="w-8 h-8 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel)] transition"
              title="Settings"
            >
              <Settings size={16} />
            </button>
          </div>
        </div>

        <SelectionBar
          count={pickedIds.length}
          playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
          showRemove={view === "Playlist" && selectedPlaylist !== null}
          fetchingLyrics={fetchingLyrics}
          onPlay={bulkPlay}
          onAddToQueue={bulkAddToQueue}
          onAddToPlaylist={bulkAddToPlaylist}
          onCreatePlaylistWith={bulkCreatePlaylist}
          onRemoveFromPlaylist={bulkRemoveFromPlaylist}
          onFetchLyrics={bulkFetchLyrics}
          onClear={clearPicks}
        />
      </header>

      <div class="p-6">
        {#if libraryState.tracks.length === 0 && !libraryState.searching}
          <div class="text-sm text-[var(--muted)] mb-8">
            No tracks found in <code>{libraryState.musicDir}</code>.
          </div>
        {/if}

        <div class="view-fade space-y-8 {fading ? 'fading' : ''}">
          {#if view === "Library"}
            <LibraryView
              tracks={libraryState.tracks}
              {displayed}
              {favoriteAlbums}
              selectedId={playerState.selected?.id ?? null}
              playing={playerState.playing}
              {openMenuTrackId}
              playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
              {pickedIds}
              {anchorId}
              bind:filter={libraryState.filter}
              {coverUrl}
              onOpenAlbum={openAlbum}
              onGoToAlbums={() => navigate("Albums")}
              onRowClick={(t) => {
                clearPicks();
                selectTrack(t, displayed);
              }}
              onTogglePick={togglePick}
              onPickRange={pickRange}
              onToggleMenu={toggleMenu}
              onCloseMenu={closeMenu}
              onContextMenu={openContextMenu}
              onPlay={playSingle}
              onPlayNext={insertPlayNext}
              onAddToQueue={appendToQueue}
              onAddToPlaylist={addToPlaylist}
              onCreatePlaylistWith={createPlaylistWithTrack}
              onGoToAlbum={goToAlbum}
              onGoToArtist={goToArtist}
              onEditMetadata={openMetadataEditor}
            />
          {/if}

          {#if view === "Albums"}
            <AlbumsView
              {albums}
              selectedAlbum={selectedAlbum}
              selectedAlbumEntry={selectedAlbumEntry}
              onSelectAlbum={setAlbumSelection}
              favorites={libraryState.favorites}
              selectedId={playerState.selected?.id ?? null}
              playing={playerState.playing}
              {openMenuTrackId}
              playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
              {pickedIds}
              {anchorId}
              {coverUrl}
              onToggleFavorite={toggleFavorite}
              onPlayAlbum={playAlbum}
              onShuffleAlbum={shuffleAlbum}
              onRowClick={(t) => {
                clearPicks();
                selectTrack(t, selectedAlbumEntry?.tracks ?? [t]);
              }}
              onTogglePick={togglePick}
              onPickRange={pickRange}
              onToggleMenu={toggleMenu}
              onCloseMenu={closeMenu}
              onContextMenu={openContextMenu}
              onPlay={playSingle}
              onPlayNext={insertPlayNext}
              onAddToQueue={appendToQueue}
              onAddToPlaylist={addToPlaylist}
              onCreatePlaylistWith={createPlaylistWithTrack}
              onGoToAlbum={goToAlbum}
              onGoToArtist={goToArtist}
              onEditMetadata={openMetadataEditor}
            />
          {/if}

          {#if view === "Artists"}
            <ArtistsView
              {artists}
              selectedArtist={selectedArtist}
              onSelectArtist={setArtistSelection}
              {artistAlbums}
              {artistTracks}
              favorites={libraryState.favorites}
              selectedId={playerState.selected?.id ?? null}
              playing={playerState.playing}
              {openMenuTrackId}
              playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
              {pickedIds}
              {anchorId}
              {coverUrl}
              onOpenAlbum={openAlbum}
              onToggleFavorite={toggleFavorite}
              onPlayArtist={playArtist}
              onShuffleArtist={shuffleArtist}
              onRowClick={(t) => {
                clearPicks();
                selectTrack(t, artistTracks);
              }}
              onTogglePick={togglePick}
              onPickRange={pickRange}
              onToggleMenu={toggleMenu}
              onCloseMenu={closeMenu}
              onContextMenu={openContextMenu}
              onPlay={playSingle}
              onPlayNext={insertPlayNext}
              onAddToQueue={appendToQueue}
              onAddToPlaylist={addToPlaylist}
              onCreatePlaylistWith={createPlaylistWithTrack}
              onGoToAlbum={goToAlbum}
              onGoToArtist={goToArtist}
              onEditMetadata={openMetadataEditor}
            />
          {/if}

          {#if view === "Tracks"}
            <TracksView
              {displayed}
              selectedId={playerState.selected?.id ?? null}
              playing={playerState.playing}
              {openMenuTrackId}
              playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
              {pickedIds}
              {anchorId}
              bind:filter={libraryState.filter}
              {coverUrl}
              onPlayAll={playAll}
              onShuffleAll={shuffleAll}
              onRowClick={(t) => {
                clearPicks();
                selectTrack(t, displayed);
              }}
              onTogglePick={togglePick}
              onPickRange={pickRange}
              onToggleMenu={toggleMenu}
              onCloseMenu={closeMenu}
              onContextMenu={openContextMenu}
              onPlay={playSingle}
              onPlayNext={insertPlayNext}
              onAddToQueue={appendToQueue}
              onAddToPlaylist={addToPlaylist}
              onCreatePlaylistWith={createPlaylistWithTrack}
              onGoToAlbum={goToAlbum}
              onGoToArtist={goToArtist}
              onEditMetadata={openMetadataEditor}
            />
          {/if}

          {#if view === "Playlist"}
            <PlaylistsView
              playlists={playlistState.playlists}
              selectedPlaylistId={selectedPlaylist}
              playlistTracks={selectedPlaylistTracks}
              selectedId={playerState.selected?.id ?? null}
              playing={playerState.playing}
              {openMenuTrackId}
              {pickedIds}
              {anchorId}
              {coverUrl}
              onSelectPlaylist={setPlaylistSelection}
              onPlayPlaylist={playAlbum}
              onShufflePlaylist={shuffleAlbum}
              onRenamePlaylist={renamePlaylist}
              onDeletePlaylist={deletePlaylist}
              onRemoveFromPlaylist={removeTrackFromPlaylist}
              onMovePlaylistTrack={movePlaylistTrack}
              onRemoveMissing={cleanMissingFromPlaylist}
              onRowClick={(t) => {
                clearPicks();
                selectTrack(t, selectedPlaylistTracks);
              }}
              onTogglePick={togglePick}
              onPickRange={pickRange}
              onToggleMenu={toggleMenu}
              onCloseMenu={closeMenu}
              onContextMenu={openContextMenu}
              onPlay={playSingle}
              onPlayNext={insertPlayNext}
              onAddToQueue={appendToQueue}
              onAddToPlaylist={addToPlaylist}
              onCreatePlaylistWith={createPlaylistWithTrack}
              onGoToAlbum={goToAlbum}
              onGoToArtist={goToArtist}
              onEditMetadata={openMetadataEditor}
            />
          {/if}
        </div>
      </div>
    </main>

    {#if playerState.queueOpen}
      <QueuePanel
        bind:open={playerState.queueOpen}
        current={playerState.selected}
        queue={playerState.queue}
        queueIndex={playerState.queueIndex}
        onSelect={playQueueIndex}
        onRemove={removeFromQueue}
        onReorder={reorderQueue}
        onClear={clearQueue}
      />
    {:else}
      <NowPlaying
        track={playerState.selected}
        {coverUrl}
        queue={playerState.queue}
        queueIndex={playerState.queueIndex}
        showLyrics={playerState.showLyrics}
        playing={playerState.playing}
        onOpenTheater={() => {
          playerState.showLyrics = true;
          playerState.theaterLyrics = true;
        }}
        onGoToAlbum={goToAlbum}
        onGoToArtist={goToArtist}
      />
    {/if}
  </div>

  <PlayerBar
    track={playerState.selected}
    coverUrl={playerState.selected ? coverUrl(playerState.selected) : null}
    nextTrack={nextTrackForPlayer}
    bind:playing={playerState.playing}
    bind:queueOpen={playerState.queueOpen}
    bind:showLyrics={playerState.showLyrics}
    bind:shuffle={playerState.shuffle}
    bind:repeat={playerState.repeat}
    onToggleShuffle={toggleShuffle}
    onPrev={playPrevQueueItem}
    onNext={playNextQueueItem}
    onAdvanceGapless={advanceGaplessTo}
    onAdvancePlay={advanceAndPlay}
    onGoToAlbum={goToAlbum}
    onGoToArtist={goToArtist}
  />

  <ContextMenu
    open={contextMenu !== null}
    x={contextMenu?.x ?? 0}
    y={contextMenu?.y ?? 0}
    playlists={playlistState.playlists.map((p) => ({ id: p.id, name: p.name }))}
    onClose={closeMenu}
    onPlay={() => contextMenu && playSingle(contextMenu.track)}
    onPlayNext={() => contextMenu && insertPlayNext(contextMenu.track)}
    onAddToQueue={() => contextMenu && appendToQueue(contextMenu.track)}
    onAddToPlaylist={(playlistId) => contextMenu && addToPlaylist(contextMenu.track.id, playlistId)}
    onCreatePlaylistWith={() => contextMenu && createPlaylistWithTrack(contextMenu.track.id)}
    onRemoveFromPlaylist={view === "Playlist" && selectedPlaylist
      ? async () => {
          if (!contextMenu || !selectedPlaylist) return;
          const trackId = contextMenu.track.id;
          closeMenu();
          await removeTrackFromPlaylist(selectedPlaylist, trackId);
        }
      : undefined}
    onGoToAlbum={() => contextMenu && goToAlbum(contextMenu.track)}
    onGoToArtist={() => contextMenu && goToArtist(contextMenu.track)}
    onEditMetadata={() => contextMenu && openMetadataEditor(contextMenu.track)}
  />

  <PlaylistNameDialog
    open={playlistDialogOpen}
    onCancel={cancelPlaylistDialog}
    onConfirm={confirmPlaylistDialog}
  />

  <SettingsModal
    open={settingsOpen}
    bind:musicDir={libraryState.musicDir}
    searching={libraryState.searching}
    {fetchingLyrics}
    {lyricsProgress}
    trackCount={libraryState.tracks.length}
    onApplyMusicDir={applyMusicDir}
    onRescan={scanLibrary}
    onFetchLibraryLyrics={fetchLibraryLyrics}
    onClose={() => (settingsOpen = false)}
  />

  {#if playerState.theaterLyrics}
    <LyricsOverlay
      track={playerState.selected}
      {coverUrl}
      onClose={() => (playerState.theaterLyrics = false)}
    />
  {/if}

  <MetadataEditor
    open={editingTrack !== null}
    track={editingTrack}
    onSaved={handleMetadataSaved}
    onClose={() => (editingTrack = null)}
  />

  <Toasts />
</div>

{#if playerState.miniMode}
  <MiniPlayer {coverUrl} />
{/if}

{#if playerState.miniTransition}
  <div class="fixed inset-0 z-[10000] bg-[var(--bg)]"></div>
{/if}