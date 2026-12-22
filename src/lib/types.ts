export interface Track {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  track_number: number | null;
  duration_secs: number;
  bitrate_kbps: number | null;
  sample_rate_hz: number | null;
  bit_depth: number | null;
  cover_path: string | null;
}