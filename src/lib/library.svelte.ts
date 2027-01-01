import { invoke } from "@tauri-apps/api/core";
import { notifyError } from "./toast.svelte";
import { settingsState } from "./settings.svelte";
import type { Track } from "./types";
import { createTrackPredicate } from "./libraryFilters";
import {
  albumArtistOf as fallbackAlbumArtistOf,
  buildAlbumArtistMap,
  canonicalAlbumKey,
  compareAlbumTrackOrder,
  compareDiscThenTrack,
  isCompilationAlbum,
  migrateFavoriteAlbumKeys,
  remapFavoriteAlbumKeys,
  trackAlbumTitle,
  type AlbumArtistMap,
  type AlbumEntry,
  type ArtistEntry,
} from "./albums";

export {
  buildAlbumArtistMap,
  compareAlbumTrackOrder,
  compareDiscThenTrack,
  migrateFavoriteAlbumKeys,
  migrateFavoriteAlbumKeys as migrateFavoriteKeys,
  remapFavoriteAlbumKeys,
  remapFavoriteAlbumKeys as remapFavoriteKeys,
};

const FAVORITES_STORAGE_KEY = "lokalmusic_fav_albums";

export interface ScanProgress {
  phase: string;
  done: number;
  total: number;
  path: string;
  added: number;
  updated: number;
  removed: number;
  unchanged: number;
}

export const libraryState = $state({
  tracks: [] as Track[],
  musicDir: "",
  searching: false,
  scanProgress: null as ScanProgress | null,
  query: "",
  filter: "All" as "All" | "Hi-Res",
  genres: [] as string[],
  decades: [] as number[],
  favorites: [] as string[],
});

function persistFavorites() {
  try {
    localStorage.setItem(FAVORITES_STORAGE_KEY, JSON.stringify(libraryState.favorites));
  } catch {}
}

function sameStringArray(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((value, index) => value === b[index]);
}

let cachedAlbumTracks: Track[] | null = null;
let cachedAlbumArtists: AlbumArtistMap = new Map();

function currentAlbumArtistMap(): AlbumArtistMap {
  if (libraryState.tracks !== cachedAlbumTracks) {
    cachedAlbumTracks = libraryState.tracks;
    cachedAlbumArtists = buildAlbumArtistMap(libraryState.tracks);
  }
  return cachedAlbumArtists;
}

export function albumArtistOf(track: Track): string {
  return (
    currentAlbumArtistMap().get(track.path) ?? fallbackAlbumArtistOf(track)
  );
}

export function albumKeyFor(track: Track): string {
  return canonicalAlbumKey(track, currentAlbumArtistMap());
}

export function loadFavorites() {
  try {
    const saved = localStorage.getItem(FAVORITES_STORAGE_KEY);
    if (saved) {
      const parsed = JSON.parse(saved);
      if (Array.isArray(parsed)) {
        libraryState.favorites = parsed.filter(
          (value): value is string => typeof value === "string"
        );
      }
    }
  } catch {}
  if (libraryState.tracks.length > 0) migrateStoredFavoriteKeys();
}

export function migrateStoredFavoriteKeys(tracks: Track[] = libraryState.tracks): boolean {
  if (libraryState.favorites.length === 0) return false;
  const migrated = migrateFavoriteAlbumKeys(libraryState.favorites, tracks);
  if (sameStringArray(migrated, libraryState.favorites)) return false;
  libraryState.favorites = migrated;
  persistFavorites();
  return true;
}

export function applyTrackUpdates(updated: Track[]): void {
  if (updated.length === 0) return;
  const previous = libraryState.tracks;
  migrateStoredFavoriteKeys(previous);
  const byPath = new Map(updated.map((track) => [track.path, track]));
  libraryState.tracks = previous.map((track) => byPath.get(track.path) ?? track);
  const remapped = remapFavoriteAlbumKeys(
    libraryState.favorites,
    previous,
    updated
  );
  if (!sameStringArray(remapped, libraryState.favorites)) {
    libraryState.favorites = remapped;
    persistFavorites();
  }
  migrateStoredFavoriteKeys();
}

export function toggleFavorite(albumKey: string) {
  if (libraryState.favorites.includes(albumKey)) {
    libraryState.favorites = libraryState.favorites.filter((k) => k !== albumKey);
  } else {
    libraryState.favorites = [...libraryState.favorites, albumKey];
  }
  persistFavorites();
}

export async function initMusicDir() {
  const savedDir = await invoke<string | null>("get_music_dir");
  if (savedDir) {
    libraryState.musicDir = savedDir;
  } else {
    libraryState.musicDir = await invoke<string>("get_default_music_dir");
  }
}

export async function loadOrScanLibrary() {
  try {
    const cached = await invoke<Track[] | null>("load_library");
    if (cached && cached.length > 0) {
      libraryState.tracks = cached;
      migrateStoredFavoriteKeys();
      if (settingsState.refreshOnStartup && libraryState.musicDir) {
        void scanLibrary();
      }
    } else if (libraryState.musicDir) {
      await scanLibrary();
    }
  } catch (e) {
    console.error("Initial load failed:", e);
    notifyError("Failed to load library", e);
  }
}

export async function applyMusicDir() {
  const dir = libraryState.musicDir.trim();
  if (!dir) return;
  try {
    await invoke("set_music_dir", { dir });
  } catch (e) {
    notifyError("Failed to save music folder", e);
    return;
  }
  await scanLibrary();
}

export async function scanLibrary() {
  if (!libraryState.musicDir || libraryState.searching) return;
  libraryState.searching = true;
  libraryState.scanProgress = {
    phase: "discovering",
    done: 0,
    total: 0,
    path: "",
    added: 0,
    updated: 0,
    removed: 0,
    unchanged: 0,
  };
  try {
    libraryState.tracks = await invoke<Track[]>("scan_library", {
      root: libraryState.musicDir,
    });
    migrateStoredFavoriteKeys();
  } catch (e) {
    const message = String(e);
    if (message !== "cancelled") {
      console.error("Scan failed:", e);
      notifyError("Failed to scan library", e);
    }
  } finally {
    libraryState.searching = false;
    libraryState.scanProgress = null;
  }
}

export async function cancelScan() {
  try {
    await invoke("cancel_library_scan");
  } catch {}
}

export function currentTrackPredicate(options: { hiRes?: boolean } = {}) {
  return createTrackPredicate({
    query: libraryState.query,
    genres: libraryState.genres,
    decades: libraryState.decades,
    hiRes: options.hiRes && libraryState.filter !== "All",
  });
}

export function matchesCurrentFilters(track: Track): boolean {
  return currentTrackPredicate()(track);
}

export function displayedTracks(): Track[] {
  return libraryState.tracks.filter(currentTrackPredicate({ hiRes: true }));
}

export function buildAlbums(applyFilters: boolean): AlbumEntry[] {
  const matches = applyFilters
    ? currentTrackPredicate()
    : createTrackPredicate({});
  const albumArtists = buildAlbumArtistMap(libraryState.tracks);
  const map = new Map<string, AlbumEntry>();
  for (const t of libraryState.tracks) {
    if (!matches(t)) continue;
    const artist = albumArtists.get(t.path) ?? fallbackAlbumArtistOf(t);
    const key = canonicalAlbumKey(t, albumArtists);
    if (!map.has(key)) {
      map.set(key, {
        key,
        album: trackAlbumTitle(t),
        artist,
        albumArtist: artist,
        isVariousArtists: false,
        cover: t,
        tracks: [],
      });
    }
    const entry = map.get(key)!;
    if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
    entry.tracks.push(t);
  }
  const albums = Array.from(map.values());
  for (const entry of albums) {
    entry.tracks.sort(compareDiscThenTrack);
    entry.isVariousArtists = isCompilationAlbum(entry.tracks, entry.albumArtist);
  }
  return albums.sort(
    (a, b) =>
      a.album.localeCompare(b.album) || a.albumArtist.localeCompare(b.albumArtist)
  );
}

export function buildArtists(applyFilters = true): ArtistEntry[] {
  const matches = applyFilters
    ? currentTrackPredicate()
    : createTrackPredicate({});
  const albumArtists = buildAlbumArtistMap(libraryState.tracks);
  const map = new Map<string, ArtistEntry>();
  for (const t of libraryState.tracks) {
    if (!matches(t)) continue;
    const artist = albumArtists.get(t.path) ?? fallbackAlbumArtistOf(t);
    if (!map.has(artist)) {
      map.set(artist, { artist, cover: t, trackCount: 0, tracks: [] });
    }
    const entry = map.get(artist)!;
    if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
    entry.trackCount++;
    entry.tracks.push(t);
  }
  const artists = Array.from(map.values());
  for (const entry of artists) {
    entry.tracks.sort(compareAlbumTrackOrder);
  }
  return artists.sort((a, b) => a.artist.localeCompare(b.artist));
}

export function favoriteAlbumsFrom(
  allAlbums: ReturnType<typeof buildAlbums>
) {
  const map = new Map(allAlbums.map((a) => [a.key, a]));
  const favoriteKeys = migrateFavoriteAlbumKeys(
    libraryState.favorites,
    libraryState.tracks
  );
  return favoriteKeys
    .map((k) => map.get(k))
    .filter((a): a is NonNullable<typeof a> => Boolean(a));
}
