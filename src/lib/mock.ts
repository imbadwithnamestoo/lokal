import type { Track } from "./types";

export function formatDuration(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function formatBadge(t: Track): string {
  if (t.bit_depth && t.sample_rate_hz) {
    const khz = Math.round(t.sample_rate_hz / 1000);
    return `FLAC ${t.bit_depth}-bit/${khz}kHz`;
  }
  if (t.bitrate_kbps) {
    return `MP3 ${t.bitrate_kbps}kbps`;
  }
  return "Audio";
}