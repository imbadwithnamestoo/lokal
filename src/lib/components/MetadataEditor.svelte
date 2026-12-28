<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import X from "lucide-svelte/icons/x";
  import { notify } from "../toast.svelte";
  import type { Track, TrackMetadataEdit } from "../types";

  let {
    open,
    track,
    onClose,
    onSaved,
  }: {
    open: boolean;
    track: Track | null;
    onClose: () => void;
    onSaved: (updated: Track) => void;
  } = $props();

  let title = $state("");
  let artist = $state("");
  let album = $state("");
  let albumArtist = $state("");
  let genre = $state("");
  let trackNumber = $state("");
  let discNumber = $state("");
  let year = $state("");
  let saving = $state(false);
  let error = $state("");

  $effect(() => {
    if (open && track) {
      title = track.title ?? "";
      artist = track.artist ?? "";
      album = track.album ?? "";
      albumArtist = track.album_artist ?? "";
      genre = track.genre ?? "";
      trackNumber = track.track_number != null ? String(track.track_number) : "";
      discNumber = track.disc_number != null ? String(track.disc_number) : "";
      year = track.year != null ? String(track.year) : "";
      error = "";
      saving = false;
    }
  });

  function parseNumber(value: string, label: string): number | null {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const num = Number(trimmed);
    if (!Number.isInteger(num) || num < 0) {
      throw new Error(`${label} must be a whole number.`);
    }
    return num > 0 ? num : null;
  }

  async function save() {
    if (!track || saving) return;
    error = "";
    let edit: TrackMetadataEdit;
    try {
      edit = {
        title: title.trim(),
        artist: artist.trim(),
        album: album.trim(),
        album_artist: albumArtist.trim() || null,
        genre: genre.trim() || null,
        track_number: parseNumber(trackNumber, "Track number"),
        disc_number: parseNumber(discNumber, "Disc number"),
        year: parseNumber(year, "Year"),
      };
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return;
    }
    saving = true;
    try {
      const updated = await invoke<Track>("update_track_metadata", {
        path: track.path,
        metadata: edit,
      });
      notify(`Saved metadata for "${updated.title}"`, "success");
      onSaved(updated);
      onClose();
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  const inputClass =
    "w-full bg-[var(--bg)] border border-[var(--border)] rounded-lg px-3 py-1.5 text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)]";
</script>

{#if open && track}
  <div
    class="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 backdrop-blur-sm"
    onclick={() => !saving && onClose()}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      class="w-[30rem] max-w-[calc(100vw-2rem)] max-h-[calc(100vh-3rem)] overflow-y-auto rounded-xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          if (!saving) onClose();
        } else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) {
          e.preventDefault();
          void save();
        }
        e.stopPropagation();
      }}
    >
      <div class="px-4 h-12 flex items-center justify-between border-b border-[var(--border)]">
        <div class="text-sm font-semibold">Edit metadata</div>
        <button
          onclick={() => !saving && onClose()}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
          title="Close"
        >
          <X size={15} />
        </button>
      </div>

      <div class="p-4 space-y-3">
        <div class="text-[11px] text-[var(--muted)] truncate" title={track.path}>
          {track.path}
        </div>

        <div class="grid grid-cols-2 gap-3">
          <label class="block col-span-2">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Title</span>
            <input bind:value={title} class={inputClass} placeholder="Track title" />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Artist</span>
            <input bind:value={artist} class={inputClass} placeholder="Artist" />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Album artist</span>
            <input bind:value={albumArtist} class={inputClass} placeholder="Album artist" />
          </label>
          <label class="block col-span-2">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Album</span>
            <input bind:value={album} class={inputClass} placeholder="Album" />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Genre</span>
            <input bind:value={genre} class={inputClass} placeholder="Genre" />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Year</span>
            <input bind:value={year} class={inputClass} inputmode="numeric" placeholder="2024" />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Track number</span>
            <input
              bind:value={trackNumber}
              class={inputClass}
              inputmode="numeric"
              placeholder="1"
            />
          </label>
          <label class="block">
            <span class="block text-[11px] text-[var(--muted)] mb-1">Disc number</span>
            <input bind:value={discNumber} class={inputClass} inputmode="numeric" placeholder="1" />
          </label>
        </div>

        {#if error}
          <div class="text-[11px] text-red-400 break-words">{error}</div>
        {/if}

        <div class="text-[11px] text-[var(--muted)]">
          Changes are written directly to the audio file's tags.
        </div>

        <div class="flex items-center justify-end gap-2 pt-1">
          <button
            onclick={() => !saving && onClose()}
            disabled={saving}
            class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
          >
            Cancel
          </button>
          <button
            onclick={save}
            disabled={saving}
            class="px-3 py-1.5 rounded-lg text-xs font-medium bg-[var(--accent)] text-white hover:brightness-110 transition disabled:opacity-50"
          >
            {saving ? "Saving…" : "Save"}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
