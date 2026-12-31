import type { Track } from "./types";

export const VARIOUS_ARTISTS = "Various Artists";

export interface AlbumEntry {
  key: string;
  album: string;
  artist: string;
  albumArtist: string;
  isVariousArtists: boolean;
  cover: Track | null;
  tracks: Track[];
}

export interface ArtistEntry {
  artist: string;
  cover: Track | null;
  trackCount: number;
  tracks: Track[];
}

function cleanValue(value: string | null | undefined): string {
  return (value ?? "").trim();
}

/**
 * The artist that owns an album. Album artist tags take precedence over the
 * track artist so compilations stay together under one canonical identity.
 */
export function trackAlbumArtist(track: Track): string {
  return cleanValue(track.album_artist) || cleanValue(track.artist) || "Unknown Artist";
}

export const albumArtistOf = trackAlbumArtist;

export function trackAlbumTitle(track: Track): string {
  return cleanValue(track.album) || "Unknown Album";
}

export type AlbumArtistMap = Map<string, string>;

function trackFolder(path: string | null | undefined): string | null {
  const raw = cleanValue(path);
  if (!raw) return null;
  const slash = Math.max(raw.lastIndexOf("/"), raw.lastIndexOf("\\"));
  if (slash < 0) return null;
  return raw.slice(0, slash);
}

/**
 * Infers an album artist for untagged compilations using album folders.
 * Tracks are only treated as a compilation when they share the same folder
 * and album title and have no album-artist tag but multiple track artists.
 * Keeping the check folder-scoped prevents unrelated albums with the same
 * title in different folders from being merged together.
 */
export function inferAlbumArtists(tracks: Track[]): Map<string, string> {
  interface FolderAlbumGroup {
    tracks: Track[];
    explicitAlbumArtists: Set<string>;
    trackArtists: Set<string>;
  }

  const groups = new Map<string, FolderAlbumGroup>();
  for (const track of tracks) {
    const album = cleanValue(track.album);
    const folder = trackFolder(track.path);
    if (!album || folder === null) continue;
    const groupKey = `${folder}\u0000${album.toLowerCase()}`;
    let group = groups.get(groupKey);
    if (!group) {
      group = {
        tracks: [],
        explicitAlbumArtists: new Set(),
        trackArtists: new Set(),
      };
      groups.set(groupKey, group);
    }
    group.tracks.push(track);
    const albumArtist = cleanValue(track.album_artist);
    if (albumArtist) group.explicitAlbumArtists.add(albumArtist);
    const artist = cleanValue(track.artist);
    if (artist) group.trackArtists.add(artist.toLowerCase());
  }

  const inferred = new Map<string, string>();
  for (const group of groups.values()) {
    if (group.explicitAlbumArtists.size > 0) continue;
    if (group.trackArtists.size <= 1) continue;
    for (const track of group.tracks) {
      inferred.set(track.path, VARIOUS_ARTISTS);
    }
  }
  return inferred;
}

/** Effective album artist for every track, including folder-based inference. */
export function buildAlbumArtistMap(tracks: Track[]): AlbumArtistMap {
  const inferred = inferAlbumArtists(tracks);
  const map: AlbumArtistMap = new Map();
  for (const track of tracks) {
    map.set(track.path, inferred.get(track.path) ?? trackAlbumArtist(track));
  }
  return map;
}

/** Canonical album identity: (album_artist || artist) + album. */
export function canonicalAlbumKey(
  track: Track,
  albumArtists?: AlbumArtistMap
): string {
  const artist = albumArtists?.get(track.path) ?? trackAlbumArtist(track);
  return `${artist}::${trackAlbumTitle(track)}`;
}

export const albumKeyFor = canonicalAlbumKey;

/** The pre-revamp key, kept for migrating saved favorite albums. */
export function legacyAlbumKey(track: Track): string {
  return `${track.artist ?? ""}::${track.album ?? ""}`;
}

export function isVariousArtists(artist: string | null | undefined): boolean {
  const normalized = cleanValue(artist).toLowerCase().replace(/\s+/g, " ");
  return (
    normalized === "various artists" ||
    normalized === "various artist" ||
    normalized === "v/a" ||
    normalized === "v.a." ||
    normalized === "va"
  );
}

function discOrder(track: Track): number {
  const disc = track.disc_number;
  return disc && disc > 0 ? disc : 1;
}

function trackOrder(track: Track): number {
  const number = track.track_number;
  return number && number > 0 ? number : Number.MAX_SAFE_INTEGER;
}

export function compareDiscThenTrack(a: Track, b: Track): number {
  return (
    discOrder(a) - discOrder(b) ||
    trackOrder(a) - trackOrder(b) ||
    (a.title ?? "").localeCompare(b.title ?? "") ||
    (a.path ?? "").localeCompare(b.path ?? "")
  );
}

/** Order tracks across albums by album title, then disc and track number. */
export function compareAlbumTrackOrder(a: Track, b: Track): number {
  return (
    trackAlbumTitle(a).localeCompare(trackAlbumTitle(b)) ||
    compareDiscThenTrack(a, b)
  );
}

export function isCompilationAlbum(
  tracks: Track[],
  albumArtist: string | null | undefined
): boolean {
  if (isVariousArtists(albumArtist)) return true;
  const artists = new Set(
    tracks.map((track) => cleanValue(track.artist).toLowerCase()).filter(Boolean)
  );
  return artists.size > 1;
}

function favoriteMigrationCandidates(track: Track): string[] {
  const candidates = new Set<string>();
  const rawArtist = track.artist ?? "";
  const rawAlbum = track.album ?? "";
  candidates.add(`${rawArtist}::${rawAlbum}`);
  const artist = cleanValue(rawArtist);
  const album = cleanValue(rawAlbum);
  candidates.add(`${artist}::${album}`);
  return Array.from(candidates);
}

/**
 * Rewrites legacy `trackArtist::album` favorite keys to canonical
 * `albumArtist::album` keys without dropping keys that cannot be resolved.
 * The operation is idempotent and safe to run on every library load.
 */
export function migrateFavoriteAlbumKeys(keys: string[], tracks: Track[]): string[] {
  const canonicalKeys = new Set<string>();
  const legacyToCanonical = new Map<string, string[]>();
  const albumArtists = buildAlbumArtistMap(tracks);

  for (const track of tracks) {
    const canonical = canonicalAlbumKey(track, albumArtists);
    canonicalKeys.add(canonical);
    for (const legacy of favoriteMigrationCandidates(track)) {
      if (legacy === canonical) continue;
      const mapped = legacyToCanonical.get(legacy);
      if (mapped) {
        if (!mapped.includes(canonical)) mapped.push(canonical);
      } else {
        legacyToCanonical.set(legacy, [canonical]);
      }
    }
  }

  const migrated: string[] = [];
  const seen = new Set<string>();
  const add = (key: string) => {
    if (seen.has(key)) return;
    seen.add(key);
    migrated.push(key);
  };

  for (const value of keys) {
    if (typeof value !== "string") continue;
    const key = value;
    if (canonicalKeys.has(key)) {
      add(key);
      continue;
    }
    const mapped = legacyToCanonical.get(key);
    if (mapped && mapped.length > 0) {
      for (const canonical of mapped) add(canonical);
      continue;
    }
    // Keep unresolved favorites rather than silently deleting saved data.
    add(key);
  }

  return migrated;
}

export const migrateFavoriteKeys = migrateFavoriteAlbumKeys;

/**
 * Remaps saved favorite keys when track metadata changes. Callers pass the
 * complete library before the edit and the updated track records so old
 * canonical keys can be matched to the new album identities.
 */
export function remapFavoriteAlbumKeys(
  keys: string[],
  previousTracks: Track[],
  updatedTracks: Track[]
): string[] {
  if (keys.length === 0 || updatedTracks.length === 0) return keys;

  const previousByPath = new Map(previousTracks.map((track) => [track.path, track]));
  const updatedByPath = new Map(updatedTracks.map((track) => [track.path, track]));
  const nextTracks = previousTracks.map((track) => updatedByPath.get(track.path) ?? track);
  const knownNextPaths = new Set(nextTracks.map((track) => track.path));
  for (const track of updatedTracks) {
    if (!knownNextPaths.has(track.path)) nextTracks.push(track);
  }

  const previousArtists = buildAlbumArtistMap(previousTracks);
  const nextArtists = buildAlbumArtistMap(nextTracks);
  const replacements = new Map<string, string[]>();

  for (const updated of updatedTracks) {
    const previous = previousByPath.get(updated.path);
    if (!previous) continue;
    const oldKey = canonicalAlbumKey(previous, previousArtists);
    const newKey = canonicalAlbumKey(updated, nextArtists);
    if (oldKey === newKey) continue;
    const targets = replacements.get(oldKey);
    if (targets) {
      if (!targets.includes(newKey)) targets.push(newKey);
    } else {
      replacements.set(oldKey, [newKey]);
    }
  }

  if (replacements.size === 0) return keys;

  const remapped: string[] = [];
  const seen = new Set<string>();
  const add = (key: string) => {
    if (seen.has(key)) return;
    seen.add(key);
    remapped.push(key);
  };

  for (const value of keys) {
    if (typeof value !== "string") continue;
    const targets = replacements.get(value);
    if (targets) {
      for (const target of targets) add(target);
      continue;
    }
    add(value);
  }

  return remapped;
}

export const remapFavoriteKeys = remapFavoriteAlbumKeys;
