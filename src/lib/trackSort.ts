import type { PlayStats, Track } from "./types";

export type TrackSortKey =
  | "default"
  | "title"
  | "artist"
  | "album"
  | "year"
  | "duration"
  | "added"
  | "plays"
  | "last_played";

export type SortDirection = "asc" | "desc";

export interface TrackSort {
  key: TrackSortKey;
  dir: SortDirection;
}

export const DEFAULT_TRACK_SORT: TrackSort = { key: "default", dir: "asc" };

const STORAGE_KEY = "lokalmusic_track_sort";

const VALID_KEYS: TrackSortKey[] = [
  "default",
  "title",
  "artist",
  "album",
  "year",
  "duration",
  "added",
  "plays",
  "last_played",
];

export function defaultSortDir(key: TrackSortKey): SortDirection {
  switch (key) {
    case "added":
    case "plays":
    case "last_played":
      return "desc";
    default:
      return "asc";
  }
}

export function loadTrackSort(): TrackSort {
  try {
    if (typeof localStorage === "undefined") return DEFAULT_TRACK_SORT;
    const saved = localStorage.getItem(STORAGE_KEY);
    if (!saved) return DEFAULT_TRACK_SORT;
    const parsed = JSON.parse(saved);
    const key = parsed?.key;
    const dir = parsed?.dir;
    if (
      typeof key === "string" &&
      VALID_KEYS.includes(key as TrackSortKey) &&
      (dir === "asc" || dir === "desc")
    ) {
      return { key: key as TrackSortKey, dir };
    }
  } catch {}
  return DEFAULT_TRACK_SORT;
}

export function saveTrackSort(sort: TrackSort) {
  try {
    if (typeof localStorage === "undefined") return;
    localStorage.setItem(STORAGE_KEY, JSON.stringify(sort));
  } catch {}
}

function compareText(a: string, b: string): number {
  return a.localeCompare(b, undefined, { sensitivity: "base" });
}

function primaryCompare(
  a: Track,
  b: Track,
  key: TrackSortKey,
  stats: Record<string, PlayStats>
): number {
  switch (key) {
    case "title":
      return compareText(a.title, b.title);
    case "artist":
      return compareText(a.artist, b.artist);
    case "album":
      return compareText(a.album, b.album);
    case "year":
      return (a.year ?? 0) - (b.year ?? 0);
    case "duration":
      return a.duration_secs - b.duration_secs;
    case "added":
      return (a.added_secs ?? 0) - (b.added_secs ?? 0);
    case "plays":
      return (
        (stats[a.id]?.play_count ?? 0) - (stats[b.id]?.play_count ?? 0)
      );
    case "last_played":
      return (
        (stats[a.id]?.last_played_secs ?? 0) -
        (stats[b.id]?.last_played_secs ?? 0)
      );
    default:
      return 0;
  }
}

/**
 * Returns a sorted copy of `tracks`. "default" keeps the incoming order.
 * Ties always fall back to the incoming order so sorting stays stable.
 */
export function sortTracks(
  tracks: Track[],
  sort: TrackSort | null | undefined,
  stats: Record<string, PlayStats>
): Track[] {
  if (!sort || sort.key === "default") return tracks;
  const dir = sort.dir === "desc" ? -1 : 1;
  const indexed = tracks.map((track, index) => ({ track, index }));
  indexed.sort((a, b) => {
    const primary = primaryCompare(a.track, b.track, sort.key, stats);
    if (primary !== 0) return primary * dir;
    return a.index - b.index;
  });
  return indexed.map((entry) => entry.track);
}
