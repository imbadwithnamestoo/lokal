import type { Track } from "./types";

export interface ParsedSearchQuery {
  text: string;
  tokens: string[];
  decades: number[];
  years: number[];
}

export interface TrackFilterOptions {
  query?: string;
  parsed?: ParsedSearchQuery;
  genres?: string[] | null;
  decades?: number[] | null;
  hiRes?: boolean;
}

export interface GenreOption {
  name: string;
  count: number;
}

export interface DecadeOption {
  start: number;
  label: string;
  count: number;
}

export function trackGenres(track: Track): string[] {
  const explicit = track.genres?.map((g) => g.trim()).filter(Boolean) ?? [];
  const values = explicit.length > 0 ? explicit : track.genre ? [track.genre] : [];
  const seen = new Set<string>();
  const genres: string[] = [];
  for (const value of values) {
    for (const part of value.split(/[;\0]/)) {
      const name = part.trim();
      if (!name) continue;
      const key = name.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      genres.push(name);
    }
  }
  return genres;
}

export function decadeOf(year: number | null | undefined): number | null {
  if (!year || year < 1000 || year > 2100) return null;
  return Math.floor(year / 10) * 10;
}

export function decadeLabel(start: number): string {
  if (start % 100 === 0 || start >= 2010) return `${start}s`;
  return `${String(start % 100).padStart(2, "0")}s`;
}

function parseDateToken(raw: string): { decade?: number; year?: number } | null {
  const token = raw.toLowerCase().replace(/[’']/g, "'");
  const shortDecade = token.match(/^'?(\d{2})'?s$/);
  if (shortDecade) {
    const n = Number(shortDecade[1]);
    if (n >= 0 && n <= 99) {
      return { decade: n >= 30 ? 1900 + n : 2000 + n };
    }
  }
  const longDecade = token.match(/^(\d{4})'?s$/);
  if (longDecade) {
    const n = Number(longDecade[1]);
    if (n >= 1000 && n <= 2100) {
      return { decade: Math.floor(n / 10) * 10 };
    }
  }
  const year = token.match(/^(\d{4})$/);
  if (year) {
    const n = Number(year[1]);
    if (n >= 1000 && n <= 2100) {
      return { year: n };
    }
  }
  return null;
}

export function parseSearchQuery(query: string): ParsedSearchQuery {
  const tokens: string[] = [];
  const decades: number[] = [];
  const years: number[] = [];
  for (const raw of query.trim().split(/\s+/).filter(Boolean)) {
    const date = parseDateToken(raw);
    if (date?.decade !== undefined) {
      if (!decades.includes(date.decade)) decades.push(date.decade);
    } else if (date?.year !== undefined) {
      if (!years.includes(date.year)) years.push(date.year);
    } else {
      tokens.push(raw.toLowerCase());
    }
  }
  return { text: tokens.join(" "), tokens, decades, years };
}

function matchesGenres(track: Track, genres: string[]): boolean {
  const wanted = new Set(
    genres.map((g) => g.trim().toLowerCase()).filter(Boolean)
  );
  if (wanted.size === 0) return true;
  return trackGenres(track).some((g) => wanted.has(g.toLowerCase()));
}

function isHiRes(track: Track): boolean {
  return (track.sample_rate_hz ?? 0) >= 96000 || (track.bit_depth ?? 0) >= 24;
}

function matchesParsed(track: Track, parsed: ParsedSearchQuery, options: TrackFilterOptions): boolean {
  if (options.hiRes && !isHiRes(track)) return false;
  if (options.genres && !matchesGenres(track, options.genres)) return false;
  if (options.decades && options.decades.length > 0) {
    const trackDecade = decadeOf(track.year);
    if (trackDecade == null || !options.decades.includes(trackDecade)) return false;
  }
  if (parsed.years.length > 0) {
    if (track.year == null || !parsed.years.includes(track.year)) return false;
  }
  if (parsed.decades.length > 0) {
    const decade = decadeOf(track.year);
    if (decade == null || !parsed.decades.includes(decade)) return false;
  }
  if (parsed.tokens.length > 0) {
    const haystack = [
      track.title,
      track.artist,
      track.album,
      track.album_artist ?? "",
      trackGenres(track).join(" "),
    ]
      .join("\n")
      .toLowerCase();
    for (const token of parsed.tokens) {
      if (!haystack.includes(token)) return false;
    }
  }
  return true;
}

export function matchesTrackFilters(track: Track, options: TrackFilterOptions): boolean {
  const parsed = options.parsed ?? parseSearchQuery(options.query ?? "");
  return matchesParsed(track, parsed, options);
}

export function createTrackPredicate(options: TrackFilterOptions): (track: Track) => boolean {
  const parsed = options.parsed ?? parseSearchQuery(options.query ?? "");
  return (track) => matchesParsed(track, parsed, options);
}

export function collectGenres(tracks: Track[]): GenreOption[] {
  const map = new Map<string, GenreOption>();
  for (const track of tracks) {
    const seen = new Set<string>();
    for (const name of trackGenres(track)) {
      const key = name.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      const entry = map.get(key);
      if (entry) {
        entry.count++;
      } else {
        map.set(key, { name, count: 1 });
      }
    }
  }
  return Array.from(map.values()).sort(
    (a, b) => b.count - a.count || a.name.localeCompare(b.name)
  );
}

export function collectDecades(tracks: Track[]): DecadeOption[] {
  const counts = new Map<number, number>();
  for (const track of tracks) {
    const decade = decadeOf(track.year);
    if (decade == null) continue;
    counts.set(decade, (counts.get(decade) ?? 0) + 1);
  }
  return Array.from(counts.entries())
    .sort(([a], [b]) => a - b)
    .map(([start, count]) => ({ start, label: decadeLabel(start), count }));
}
