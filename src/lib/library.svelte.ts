import { invoke } from "@tauri-apps/api/core";
import { notifyError } from "./toast.svelte";
import type { Track } from "./types";

export const libraryState = $state({
  tracks: [] as Track[],
  musicDir: "",
  searching: false,
  query: "",
  filter: "All" as "All" | "Hi-Res",
  favorites: [] as string[],
});

export function loadFavorites() {
  try {
    const saved = localStorage.getItem("lokal_fav_albums");
    if (saved) libraryState.favorites = JSON.parse(saved);
  } catch {}
}

export function toggleFavorite(albumKey: string) {
  if (libraryState.favorites.includes(albumKey)) {
    libraryState.favorites = libraryState.favorites.filter((k) => k !== albumKey);
  } else {
    libraryState.favorites = [...libraryState.favorites, albumKey];
  }
  localStorage.setItem("lokal_fav_albums", JSON.stringify(libraryState.favorites));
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
  libraryState.searching = true;
  try {
    const cached = await invoke<Track[] | null>("load_library");
    if (cached && cached.length > 0) {
      libraryState.tracks = cached;
    } else if (libraryState.musicDir) {
      libraryState.tracks = await invoke<Track[]>("scan_library", {
        root: libraryState.musicDir,
      });
    }
  } catch (e) {
    console.error("Initial load failed:", e);
    notifyError("Failed to load library", e);
  } finally {
    libraryState.searching = false;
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
  if (!libraryState.musicDir) return;
  libraryState.searching = true;
  try {
    libraryState.tracks = await invoke<Track[]>("scan_library", {
      root: libraryState.musicDir,
    });
  } catch (e) {
    console.error("Scan failed:", e);
    notifyError("Failed to scan library", e);
  } finally {
    libraryState.searching = false;
  }
}

export function displayedTracks(): Track[] {
  const q = libraryState.query.trim().toLowerCase();
  let list =
    libraryState.filter === "All"
      ? libraryState.tracks
      : libraryState.tracks.filter(
          (t) => (t.sample_rate_hz ?? 0) >= 96000 || (t.bit_depth ?? 0) >= 24
        );
  if (!q) return list;
  return list.filter(
    (t) =>
      t.title.toLowerCase().includes(q) ||
      t.artist.toLowerCase().includes(q) ||
      t.album.toLowerCase().includes(q)
  );
}

export function buildAlbums(filterByQuery: boolean) {
  const q = filterByQuery ? libraryState.query.trim().toLowerCase() : "";
  const map = new Map<
    string,
    { key: string; album: string; artist: string; cover: Track | null; tracks: Track[] }
  >();
  for (const t of libraryState.tracks) {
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
}

export function buildArtists() {
  const q = libraryState.query.trim().toLowerCase();
  const map = new Map<
    string,
    { artist: string; cover: Track | null; trackCount: number; tracks: Track[] }
  >();
  for (const t of libraryState.tracks) {
    if (q && !t.artist.toLowerCase().includes(q)) continue;
    if (!map.has(t.artist)) {
      map.set(t.artist, { artist: t.artist, cover: t, trackCount: 0, tracks: [] });
    }
    const entry = map.get(t.artist)!;
    if (!entry.cover?.cover_path && t.cover_path) entry.cover = t;
    entry.trackCount++;
    entry.tracks.push(t);
  }
  return Array.from(map.values()).sort((a, b) => a.artist.localeCompare(b.artist));
}

export function favoriteAlbumsFrom(
  allAlbums: ReturnType<typeof buildAlbums>
) {
  const map = new Map(allAlbums.map((a) => [a.key, a]));
  return libraryState.favorites
    .map((k) => map.get(k))
    .filter((a): a is NonNullable<typeof a> => Boolean(a));
}