export interface LyricLine {
  time: number;
  text: string;
}

export interface ParsedLyrics {
  synced: boolean;
  lines: LyricLine[];
}

const TIME_RE = /\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;
const META_RE = /^\[[a-zA-Z]+:[^\]]*\]$/;

export function parseLrc(raw: string): LyricLine[] {
  const lines: LyricLine[] = [];
  for (const rawLine of raw.split(/\r?\n/)) {
    const stamps: number[] = [];
    let match: RegExpExecArray | null;
    TIME_RE.lastIndex = 0;
    let lastIndex = 0;
    while ((match = TIME_RE.exec(rawLine)) !== null) {
      const min = parseInt(match[1], 10);
      const sec = parseInt(match[2], 10);
      const fracRaw = match[3] ?? "0";
      const frac = parseInt(fracRaw, 10) / Math.pow(10, fracRaw.length);
      stamps.push(min * 60 + sec + frac);
      lastIndex = TIME_RE.lastIndex;
    }
    if (stamps.length === 0) continue;
    const text = rawLine.slice(lastIndex).trim();
    for (const time of stamps) {
      lines.push({ time, text });
    }
  }
  lines.sort((a, b) => a.time - b.time);
  return lines;
}

export function parseLyrics(raw: string): ParsedLyrics {
  const syncedLines = parseLrc(raw);
  if (syncedLines.length > 0) {
    return { synced: true, lines: syncedLines };
  }
  const plainLines = raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !META_RE.test(line))
    .map((text) => ({ time: Number.POSITIVE_INFINITY, text }));
  return { synced: false, lines: plainLines };
}

export function findActiveIndex(lines: LyricLine[], positionSecs: number): number {
  let active = -1;
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].time <= positionSecs) {
      active = i;
    } else {
      break;
    }
  }
  return active;
}
