import { invoke } from "@tauri-apps/api/core";
import { notify, notifyError } from "./toast.svelte";

export interface Playlist {
  id: string;
  name: string;
  track_ids: string[];
  created_secs: number;
}

export const playlistState = $state({
  playlists: [] as Playlist[],
});

function makePlaylistId(): string {
  return `pl_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`;
}

async function persist() {
  try {
    await invoke("save_playlists_command", { playlists: playlistState.playlists });
  } catch (e) {
    console.error("Playlist save failed:", e);
    notifyError("Failed to save playlists", e);
  }
}

export async function loadPlaylistsFromDisk() {
  try {
    const loaded = await invoke<Playlist[]>("load_playlists_command");
    playlistState.playlists = loaded ?? [];
  } catch (e) {
    console.error("Playlist load failed:", e);
    notifyError("Failed to load playlists", e);
  }
}

export async function createPlaylist(name: string): Promise<Playlist> {
  const pl: Playlist = {
    id: makePlaylistId(),
    name: name.trim() || "New Playlist",
    track_ids: [],
    created_secs: Math.floor(Date.now() / 1000),
  };
  playlistState.playlists = [...playlistState.playlists, pl];
  await persist();
  return pl;
}

export async function addToPlaylist(trackId: string, playlistId: string) {
  playlistState.playlists = playlistState.playlists.map((p) =>
    p.id === playlistId && !p.track_ids.includes(trackId)
      ? { ...p, track_ids: [...p.track_ids, trackId] }
      : p
  );
  await persist();
}

export async function addManyToPlaylist(trackIds: string[], playlistId: string) {
  const ids = Array.from(new Set(trackIds));
  playlistState.playlists = playlistState.playlists.map((p) => {
    if (p.id !== playlistId) return p;
    const existing = new Set(p.track_ids);
    const toAdd = ids.filter((id) => !existing.has(id));
    return { ...p, track_ids: [...p.track_ids, ...toAdd] };
  });
  await persist();
}

export async function removeFromPlaylist(playlistId: string, trackId: string) {
  playlistState.playlists = playlistState.playlists.map((p) =>
    p.id === playlistId
      ? { ...p, track_ids: p.track_ids.filter((id) => id !== trackId) }
      : p
  );
  await persist();
}

export async function removeManyFromPlaylist(playlistId: string, trackIds: string[]) {
  const drop = new Set(trackIds);
  playlistState.playlists = playlistState.playlists.map((p) =>
    p.id === playlistId
      ? { ...p, track_ids: p.track_ids.filter((id) => !drop.has(id)) }
      : p
  );
  await persist();
}

export async function movePlaylistTrack(
  playlistId: string,
  trackId: string,
  targetId: string,
  after: boolean
) {
  playlistState.playlists = playlistState.playlists.map((p) => {
    if (p.id !== playlistId) return p;
    const ids = [...p.track_ids];
    const from = ids.indexOf(trackId);
    if (from < 0) return p;
    ids.splice(from, 1);
    const targetIdx = ids.indexOf(targetId);
    if (targetIdx < 0) return p;
    ids.splice(after ? targetIdx + 1 : targetIdx, 0, trackId);
    return { ...p, track_ids: ids };
  });
  await persist();
}

export async function removeMissingFromPlaylist(playlistId: string, validTrackIds: string[]) {
  const valid = new Set(validTrackIds);
  let removed = 0;
  playlistState.playlists = playlistState.playlists.map((p) => {
    if (p.id !== playlistId) return p;
    const kept = p.track_ids.filter((id) => valid.has(id));
    removed = p.track_ids.length - kept.length;
    return { ...p, track_ids: kept };
  });
  await persist();
  if (removed > 0) {
    notify(`Removed ${removed} unavailable ${removed === 1 ? "track" : "tracks"}`, "success");
  }
}

export async function renamePlaylist(id: string, name: string) {
  playlistState.playlists = playlistState.playlists.map((p) =>
    p.id === id ? { ...p, name } : p
  );
  await persist();
}

export async function deletePlaylist(id: string) {
  playlistState.playlists = playlistState.playlists.filter((p) => p.id !== id);
  await persist();
}