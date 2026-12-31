export interface Track {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  track_number: number | null;
  duration_secs: number;
  added_secs: number;
  bitrate_kbps: number | null;
  sample_rate_hz: number | null;
  bit_depth: number | null;
  cover_path: string | null;
  album_artist?: string | null;
  genre?: string | null;
  genres?: string[] | null;
  year?: number | null;
  disc_number?: number | null;
}

export interface TrackMetadataEdit {
  title: string;
  artist: string;
  album: string;
  album_artist: string | null;
  genre: string | null;
  genres: string[];
  track_number: number | null;
  disc_number: number | null;
  year: number | null;
  cover_path?: string | null;
  remove_cover?: boolean;
}

export interface PlayStats {
  play_count: number;
  last_played_secs: number;
}

export interface MetadataUpdateFailure {
  path: string;
  error: string;
}

export interface MetadataUpdateResult {
  updated: Track[];
  failures: MetadataUpdateFailure[];
}

export interface MetadataLookupPreview {
  genres: string[];
  year: number | null;
  matched_title?: string | null;
  matched_artist?: string | null;
  confidence: number;
  found: boolean;
}