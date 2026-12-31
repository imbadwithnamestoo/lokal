<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import X from "lucide-svelte/icons/x";
  import Tags from "lucide-svelte/icons/tags";
  import Music from "lucide-svelte/icons/music";
  import Sparkles from "lucide-svelte/icons/sparkles";
  import Search from "lucide-svelte/icons/search";
  import LoaderCircle from "lucide-svelte/icons/loader-circle";
  import RotateCcw from "lucide-svelte/icons/rotate-ccw";
  import TriangleAlert from "lucide-svelte/icons/triangle-alert";
  import Info from "lucide-svelte/icons/info";
  import Plus from "lucide-svelte/icons/plus";
  import ImagePlus from "lucide-svelte/icons/image-plus";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import { notify } from "../toast.svelte";
  import { trackGenres } from "../libraryFilters";
  import { albumKeyFor } from "../library.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import type {
    MetadataLookupPreview,
    MetadataUpdateResult,
    Track,
    TrackMetadataEdit,
  } from "../types";

  type TextField = "title" | "artist" | "album" | "albumArtist";
  type NumberField = "year" | "trackNumber" | "discNumber";
  type Field = TextField | NumberField | "genres";

  let {
    open,
    tracks,
    genreSuggestions = [],
    coverUrl,
    onClose,
    onSaved,
  }: {
    open: boolean;
    tracks: Track[];
    genreSuggestions?: string[];
    coverUrl?: (track: Track | null) => string | null;
    onClose: () => void;
    onSaved: (updated: Track[]) => void;
  } = $props();

  let title = $state("");
  let artist = $state("");
  let album = $state("");
  let albumArtist = $state("");
  let year = $state("");
  let trackNumber = $state("");
  let discNumber = $state("");
  let genres = $state<string[]>([]);
  let genreInput = $state("");

  type CoverAction = "keep" | "replace" | "remove";
  let coverAction = $state<CoverAction>("keep");
  let coverDataUrl = $state<string | null>(null);
  let coverPath = $state<string | null>(null);
  let coverFileName = $state("");
  let coverError = $state("");
  let coverPickerOpen = $state(false);

  let touched = $state<Record<Field, boolean>>({
    title: false,
    artist: false,
    album: false,
    albumArtist: false,
    year: false,
    trackNumber: false,
    discNumber: false,
    genres: false,
  });

  let mixed = $state<Record<Exclude<Field, "genres">, boolean>>({
    title: false,
    artist: false,
    album: false,
    albumArtist: false,
    year: false,
    trackNumber: false,
    discNumber: false,
  });
  let mixedGenres = $state(false);

  let initialTitle = "";
  let initialArtist = "";
  let initialAlbum = "";
  let initialAlbumArtist = "";
  let initialYear = "";
  let initialTrackNumber = "";
  let initialDiscNumber = "";
  let initialGenres: string[] = [];

  let saving = $state(false);
  let saveError = $state("");
  let failures = $state<{ title: string; path: string; error: string }[]>([]);
  let confirmDiscard = $state(false);
  let lookupLoading = $state(false);
  let lookupMessage = $state("");
  let lookupError = $state("");
  let lookupPrevious = $state<{
    genres: string[];
    year: string;
    genresTouched: boolean;
    yearTouched: boolean;
  } | null>(null);

  let titleInput: HTMLInputElement | undefined = $state();

  let primary = $derived(tracks[0] ?? null);
  let count = $derived(tracks.length);
  let single = $derived(count === 1);
  let existingArtUrl = $derived(coverUrl && primary ? coverUrl(primary) : null);
  let artUrl = $derived(
    coverAction === "replace"
      ? coverDataUrl
      : coverAction === "remove"
        ? null
        : existingArtUrl
  );

  let hasChanges = $derived(
    Object.values(touched).some(Boolean) ||
      genreInput.trim().length > 0 ||
      coverAction !== "keep"
  );
  let changedFieldCount = $derived(
    Object.values(touched).filter(Boolean).length +
      (genreInput.trim().length > 0 ? 1 : 0) +
      (coverAction !== "keep" ? 1 : 0)
  );

  function emptyTouched(): Record<Field, boolean> {
    return {
      title: false,
      artist: false,
      album: false,
      albumArtist: false,
      year: false,
      trackNumber: false,
      discNumber: false,
      genres: false,
    };
  }

  function markTouched(field: Field) {
    if (!touched[field]) {
      touched = { ...touched, [field]: true } as Record<Field, boolean>;
    }
  }

  function commonText(
    list: Track[],
    get: (track: Track) => string | null | undefined
  ): { value: string; mixed: boolean } {
    if (list.length === 0) return { value: "", mixed: false };
    const first = (get(list[0]) ?? "").trim();
    const differs = list.some((track) => (get(track) ?? "").trim() !== first);
    return { value: differs ? "" : first, mixed: differs };
  }

  function commonNumber(
    list: Track[],
    get: (track: Track) => number | null | undefined
  ): { value: string; mixed: boolean } {
    if (list.length === 0) return { value: "", mixed: false };
    const first = get(list[0]) ?? null;
    const differs = list.some((track) => (get(track) ?? null) !== first);
    return {
      value: differs || first == null ? "" : String(first),
      mixed: differs,
    };
  }

  function sameGenreList(a: string[], b: string[]): boolean {
    return (
      a.length === b.length &&
      a.every((value, index) => value.toLowerCase() === b[index]?.toLowerCase())
    );
  }

  function loadFromTracks(list: Track[]) {
    if (list.length === 0) return;
    const titleValue = commonText(list, (track) => track.title);
    const artistValue = commonText(list, (track) => track.artist);
    const albumValue = commonText(list, (track) => track.album);
    const albumArtistValue = commonText(list, (track) => track.album_artist);
    const yearValue = commonNumber(list, (track) => track.year);
    const trackValue = commonNumber(list, (track) => track.track_number);
    const discValue = commonNumber(list, (track) => track.disc_number);

    const firstGenres = trackGenres(list[0]);
    const genresDiffer = list.some(
      (track) => !sameGenreList(trackGenres(track), firstGenres)
    );
    const nextGenres = genresDiffer ? [] : [...firstGenres];

    title = titleValue.value;
    artist = artistValue.value;
    album = albumValue.value;
    albumArtist = albumArtistValue.value;
    year = yearValue.value;
    trackNumber = trackValue.value;
    discNumber = discValue.value;
    genres = [...nextGenres];
    genreInput = "";
    coverAction = "keep";
    coverDataUrl = null;
    coverPath = null;
    coverFileName = "";
    coverError = "";
    coverPickerOpen = false;

    mixed = {
      title: titleValue.mixed,
      artist: artistValue.mixed,
      album: albumValue.mixed,
      albumArtist: albumArtistValue.mixed,
      year: yearValue.mixed,
      trackNumber: trackValue.mixed,
      discNumber: discValue.mixed,
    };
    mixedGenres = genresDiffer;

    initialTitle = titleValue.value;
    initialArtist = artistValue.value;
    initialAlbum = albumValue.value;
    initialAlbumArtist = albumArtistValue.value;
    initialYear = yearValue.value;
    initialTrackNumber = trackValue.value;
    initialDiscNumber = discValue.value;
    initialGenres = [...nextGenres];

    touched = emptyTouched();
    saving = false;
    saveError = "";
    failures = [];
    confirmDiscard = false;
    lookupLoading = false;
    lookupMessage = "";
    lookupError = "";
    lookupPrevious = null;

    requestAnimationFrame(() => {
      titleInput?.focus();
      titleInput?.select();
    });
  }

  $effect(() => {
    if (!open) return;
    const list = tracks;
    loadFromTracks(list);
  });

  function resetField(field: Field) {
    switch (field) {
      case "title":
        title = initialTitle;
        break;
      case "artist":
        artist = initialArtist;
        break;
      case "album":
        album = initialAlbum;
        break;
      case "albumArtist":
        albumArtist = initialAlbumArtist;
        break;
      case "year":
        year = initialYear;
        lookupMessage = "";
        lookupPrevious = null;
        break;
      case "trackNumber":
        trackNumber = initialTrackNumber;
        break;
      case "discNumber":
        discNumber = initialDiscNumber;
        break;
      case "genres":
        genres = [...initialGenres];
        genreInput = "";
        lookupMessage = "";
        lookupPrevious = null;
        break;
    }
    touched = { ...touched, [field]: false } as Record<Field, boolean>;
  }

  function resetCover() {
    coverAction = "keep";
    coverDataUrl = null;
    coverPath = null;
    coverFileName = "";
    coverError = "";
    coverPickerOpen = false;
  }

  function chooseCover() {
    if (saving) return;
    coverError = "";
    coverPickerOpen = true;
  }

  function removeCover() {
    if (saving) return;
    coverError = "";
    coverAction = "remove";
    coverDataUrl = null;
    coverPath = null;
    coverFileName = "";
    coverPickerOpen = false;
  }

  async function handleCoverPicked(path: string) {
    coverPickerOpen = false;
    coverError = "";
    try {
      const dataUrl = await invoke<string>("read_image_file", { path });
      coverDataUrl = dataUrl;
      coverPath = path;
      coverFileName = path.split(/[\\/]/).pop() || path;
      coverAction = "replace";
    } catch (e) {
      coverError = String(e);
    }
  }

  function resetAll() {
    title = initialTitle;
    artist = initialArtist;
    album = initialAlbum;
    albumArtist = initialAlbumArtist;
    year = initialYear;
    trackNumber = initialTrackNumber;
    discNumber = initialDiscNumber;
    genres = [...initialGenres];
    genreInput = "";
    resetCover();
    touched = emptyTouched();
    saveError = "";
    failures = [];
    confirmDiscard = false;
    lookupMessage = "";
    lookupError = "";
    lookupPrevious = null;
    requestAnimationFrame(() => {
      titleInput?.focus();
      titleInput?.select();
    });
  }

  function normalizeGenreList(list: string[]): string[] {
    const seen = new Set<string>();
    const result: string[] = [];
    for (const item of list) {
      const name = item.trim();
      if (!name) continue;
      const key = name.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      result.push(name);
    }
    return result;
  }

  function addGenre(raw: string) {
    const additions = raw
      .split(/[;,]/)
      .map((part) => part.trim())
      .filter(Boolean);
    if (additions.length === 0) return;
    const next = [...genres];
    let added = false;
    for (const name of additions) {
      const key = name.toLowerCase();
      if (next.some((existing) => existing.toLowerCase() === key)) continue;
      next.push(name);
      added = true;
    }
    genreInput = "";
    if (added) {
      genres = next;
      markTouched("genres");
    }
  }

  function commitGenreInput() {
    const value = genreInput.trim();
    if (value) addGenre(value);
  }

  function removeGenre(index: number) {
    genres = genres.filter((_, i) => i !== index);
    markTouched("genres");
  }

  function handleGenreKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      e.stopPropagation();
      addGenre(genreInput);
      return;
    }
    if (e.key === "," || e.key === ";") {
      e.preventDefault();
      e.stopPropagation();
      addGenre(genreInput);
      return;
    }
    if (e.key === "Backspace" && genreInput === "" && genres.length > 0) {
      e.preventDefault();
      removeGenre(genres.length - 1);
    }
  }

  let availableGenreSuggestions = $derived.by(() => {
    const existing = new Set(genres.map((genre) => genre.toLowerCase()));
    const needle = genreInput.trim().toLowerCase();
    const seen = new Set<string>();
    const result: string[] = [];
    for (const suggestion of genreSuggestions) {
      const name = suggestion.trim();
      if (!name) continue;
      const key = name.toLowerCase();
      if (existing.has(key) || seen.has(key)) continue;
      if (needle && !key.includes(needle)) continue;
      seen.add(key);
      result.push(name);
      if (result.length >= 8) break;
    }
    return result;
  });

  function numberError(field: NumberField, value: string): string {
    const trimmed = value.trim();
    if (!trimmed) return "";
    if (!/^\d+$/.test(trimmed)) {
      return field === "year" ? "Use a four-digit year." : "Use a whole number.";
    }
    const valueNumber = Number(trimmed);
    if (field === "year") {
      if (valueNumber < 1000 || valueNumber > 2100) {
        return "Year must be between 1000 and 2100.";
      }
    } else if (valueNumber < 1) {
      return "Enter 1 or higher.";
    } else if (valueNumber > 9999) {
      return "Number is too large.";
    }
    return "";
  }

  let yearError = $derived(touched.year ? numberError("year", year) : "");
  let trackNumberError = $derived(
    touched.trackNumber ? numberError("trackNumber", trackNumber) : ""
  );
  let discNumberError = $derived(
    touched.discNumber ? numberError("discNumber", discNumber) : ""
  );
  let hasFieldErrors = $derived(
    Boolean(yearError || trackNumberError || discNumberError)
  );

  function knownAlbum(value: string): string {
    const lower = value.trim().toLowerCase();
    if (
      !lower ||
      lower === "unknown" ||
      lower === "unknown album" ||
      lower === "untitled" ||
      lower === "untitled album"
    ) {
      return "";
    }
    return lower;
  }

  let canLookup = $derived.by(() => {
    if (tracks.length === 0) return false;
    if (tracks.length > 1 && !knownAlbum(tracks[0].album)) return false;
    const first = albumKeyFor(tracks[0]).toLowerCase();
    return tracks.every((track) => albumKeyFor(track).toLowerCase() === first);
  });

  async function lookupCatalog() {
    const track = primary;
    if (!track || lookupLoading || !canLookup) return;
    lookupLoading = true;
    lookupError = "";
    lookupMessage = "";
    lookupPrevious = null;
    try {
      const result = await invoke<MetadataLookupPreview>("lookup_track_metadata", {
        title: track.title,
        artist: track.artist,
        album: track.album,
        albumArtist: track.album_artist ?? null,
      });
      if (!result.found) {
        lookupError = "No catalog match with genres or a release year.";
        return;
      }
      lookupPrevious = {
        genres: [...genres],
        year,
        genresTouched: touched.genres,
        yearTouched: touched.year,
      };
      if (result.genres.length > 0) {
        genres = normalizeGenreList(result.genres);
        genreInput = "";
        markTouched("genres");
      }
      if (result.year) {
        year = String(result.year);
        markTouched("year");
      }
      const match = [result.matched_title, result.matched_artist]
        .filter(Boolean)
        .join(" — ");
      lookupMessage = `${match || "Catalog match"} · ${result.confidence}% confidence. Review before saving.`;
    } catch (e) {
      lookupError = String(e);
    } finally {
      lookupLoading = false;
    }
  }

  function undoLookup() {
    if (!lookupPrevious) return;
    genres = [...lookupPrevious.genres];
    year = lookupPrevious.year;
    touched = {
      ...touched,
      genres: lookupPrevious.genresTouched,
      year: lookupPrevious.yearTouched,
    };
    lookupPrevious = null;
    lookupMessage = "";
    lookupError = "";
  }

  function parsedNumber(
    field: NumberField,
    raw: string,
    fallback: number | null | undefined
  ): number | null {
    if (!touched[field]) return fallback ?? null;
    const trimmed = raw.trim();
    if (!trimmed) return null;
    const value = Number(trimmed);
    return Number.isInteger(value) && value > 0 ? value : null;
  }

  function buildEdit(track: Track): TrackMetadataEdit {
    const nextGenres = touched.genres
      ? normalizeGenreList(genres)
      : trackGenres(track);
    return {
      title: touched.title ? title.trim() : track.title,
      artist: touched.artist ? artist.trim() : track.artist,
      album: touched.album ? album.trim() : track.album,
      album_artist: touched.albumArtist
        ? albumArtist.trim() || null
        : (track.album_artist ?? null),
      genre: nextGenres[0] ?? null,
      genres: nextGenres,
      track_number: parsedNumber("trackNumber", trackNumber, track.track_number),
      disc_number: parsedNumber("discNumber", discNumber, track.disc_number),
      year: parsedNumber("year", year, track.year),
      cover_path: coverAction === "replace" ? coverPath : null,
      remove_cover: coverAction === "remove",
    };
  }

  async function save() {
    if (!tracks.length || saving) return;
    commitGenreInput();
    if (yearError || trackNumberError || discNumberError) {
      saveError = "Fix the highlighted fields before saving.";
      return;
    }
    if (!Object.values(touched).some(Boolean) && coverAction === "keep") return;
    saveError = "";
    failures = [];
    saving = true;
    try {
      const updates = tracks.map((track) => ({
        path: track.path,
        metadata: buildEdit(track),
      }));
      const result = await invoke<MetadataUpdateResult>("update_tracks_metadata", {
        updates,
      });
      if (result.updated.length > 0) {
        onSaved(result.updated);
      }
      if (result.failures.length > 0) {
        const titles = new Map(tracks.map((track) => [track.path, track.title]));
        failures = result.failures.map((failure) => ({
          ...failure,
          title: titles.get(failure.path) ?? failure.path,
        }));
        saveError =
          result.updated.length > 0
            ? `Saved ${result.updated.length} of ${tracks.length} tracks. ${result.failures.length} failed.`
            : `Could not save metadata. ${result.failures.length} file${result.failures.length === 1 ? "" : "s"} failed.`;
        if (result.updated.length > 0) {
          notify(
            `Saved metadata for ${result.updated.length} track${result.updated.length === 1 ? "" : "s"}`,
            "info"
          );
        }
        return;
      }
      if (result.updated.length === 1) {
        notify(`Saved metadata for "${result.updated[0].title}"`, "success");
      } else {
        notify(`Saved metadata for ${result.updated.length} tracks`, "success");
      }
      onClose();
    } catch (e) {
      saveError = String(e);
      notify("Failed to save metadata", "error");
    } finally {
      saving = false;
    }
  }

  function attemptClose() {
    if (saving) return;
    if (hasChanges) {
      confirmDiscard = true;
      return;
    }
    onClose();
  }

  function discardAndClose() {
    confirmDiscard = false;
    onClose();
  }

  function handleDialogKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (saving) return;
      if (confirmDiscard) confirmDiscard = false;
      else attemptClose();
      return;
    }
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      e.stopPropagation();
      void save();
      return;
    }
    e.stopPropagation();
  }

  function formatDuration(seconds: number): string {
    const safe = Math.max(0, Math.floor(seconds || 0));
    const minutes = Math.floor(safe / 60);
    const secs = safe % 60;
    return `${minutes}:${secs.toString().padStart(2, "0")}`;
  }

  let formatSummary = $derived.by(() => {
    const track = primary;
    if (!track) return "";
    const parts: string[] = [];
    const extension = track.path.split(".").pop()?.toUpperCase();
    if (extension && extension.length <= 4) parts.push(extension);
    if (track.sample_rate_hz) {
      const khz = track.sample_rate_hz / 1000;
      parts.push(`${Number.isInteger(khz) ? khz : khz.toFixed(1)} kHz`);
    }
    if (track.bit_depth) {
      parts.push(`${track.bit_depth}-bit`);
    }
    if (track.bitrate_kbps) {
      parts.push(`${track.bitrate_kbps} kbps`);
    }
    return parts.join(" · ") || "Audio";
  });

  let singleDuration = $derived(primary ? formatDuration(primary.duration_secs) : "");
  let totalDuration = $derived(
    formatDuration(
      tracks.reduce((sum, track) => sum + (track.duration_secs || 0), 0)
    )
  );
  let albumCount = $derived(
    new Set(tracks.map((track) => albumKeyFor(track).toLowerCase())).size
  );
  let artistCount = $derived(
    new Set(tracks.map((track) => track.artist)).size
  );

  function inputClass(hasError: boolean): string {
    return hasError
      ? "w-full bg-[var(--bg)] border border-red-400/60 rounded-lg px-3 py-2 text-xs text-[var(--text)] placeholder:text-red-400/60 outline-none focus:border-red-400 focus:ring-2 focus:ring-red-400/15 transition"
      : "w-full bg-[var(--bg)] border border-[var(--border)] rounded-lg px-3 py-2 text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)] focus:ring-2 focus:ring-[var(--accent)]/15 transition";
  }

  function numberPlaceholder(
    field: NumberField,
    isMixed: boolean,
    fallback: string
  ): string {
    if (isMixed && !touched[field]) return "Mixed";
    return fallback;
  }
</script>

{#snippet fieldLabel(text: string, field: Field, isMixed: boolean)}
  <span class="flex items-center justify-between gap-2 mb-1.5 min-h-4">
    <span class="flex items-center gap-1.5 text-[11px] text-[var(--muted)]">
      {text}
      {#if isMixed && !touched[field]}
        <span
          class="px-1.5 py-px rounded bg-[var(--border)]/70 text-[9px] uppercase tracking-wider text-[var(--muted)]"
        >
          Mixed
        </span>
      {/if}
    </span>
    {#if touched[field]}
      <button
        type="button"
        onclick={() => resetField(field)}
        class="flex items-center gap-1 text-[10px] text-[var(--muted)] hover:text-[var(--accent)] transition"
        title="Revert {text.toLowerCase()}"
      >
        <RotateCcw size={10} />
        Reset
      </button>
    {/if}
  </span>
{/snippet}

{#if open && tracks.length > 0}
  <div
    class="fixed inset-0 z-[100] flex items-center justify-center bg-black/55 backdrop-blur-sm p-4"
    onclick={attemptClose}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="metadata-editor-title"
      tabindex="-1"
      class="w-full max-w-3xl max-h-[calc(100vh-2rem)] flex flex-col overflow-hidden rounded-2xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl"
      onclick={(e) => e.stopPropagation()}
      onkeydown={handleDialogKeydown}
    >
      <div
        class="flex items-center justify-between gap-3 px-5 py-3.5 border-b border-[var(--border)] shrink-0"
      >
        <div class="flex items-center gap-3 min-w-0">
          <div
            class="w-8 h-8 rounded-lg bg-[var(--accent)]/15 text-[var(--accent)] flex items-center justify-center shrink-0"
          >
            <Tags size={16} />
          </div>
          <div class="min-w-0">
            <div class="flex items-center gap-2 min-w-0">
              <h2 id="metadata-editor-title" class="text-sm font-semibold truncate">
                {single ? "Edit metadata" : `Edit metadata for ${count} tracks`}
              </h2>
              {#if hasChanges && !saving}
                <span
                  class="hidden sm:inline-flex items-center px-2 py-0.5 rounded-full border border-[var(--accent)]/30 bg-[var(--accent)]/10 text-[10px] text-[var(--accent)] whitespace-nowrap"
                >
                  Unsaved changes
                </span>
              {/if}
            </div>
            <div class="text-[11px] text-[var(--muted)] truncate">
              {#if single}
                {primary?.artist || "Unknown artist"} · {primary?.album || "Unknown album"}
              {:else}
                {count} selected tracks · untouched fields stay as they are
              {/if}
            </div>
          </div>
        </div>
        <button
          type="button"
          onclick={attemptClose}
          disabled={saving}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50 shrink-0"
          title="Close"
        >
          <X size={15} />
        </button>
      </div>

      <div class="flex-1 min-h-0 overflow-y-auto">
        <div class="p-5 space-y-4">
          <div class="grid md:grid-cols-[13rem_1fr] gap-5">
            <aside class="space-y-3">
              <div class="space-y-1.5">
                <div
                  class="aspect-square w-full rounded-xl overflow-hidden border border-[var(--border)] bg-gradient-to-br from-zinc-800 to-zinc-950 flex items-center justify-center relative"
                >
                  {#if artUrl}
                    <img src={artUrl} alt="" class="w-full h-full object-cover" />
                  {:else}
                    <Music size={30} class="opacity-25" />
                  {/if}
                  {#if !single}
                    <span
                      class="absolute top-2 right-2 px-1.5 py-0.5 rounded-md bg-black/60 backdrop-blur-sm text-[10px] text-white tabular-nums"
                    >
                      {count} tracks
                    </span>
                  {/if}
                  {#if coverAction === "replace"}
                    <span
                      class="absolute top-2 left-2 px-1.5 py-0.5 rounded-md bg-[var(--accent)]/90 text-[9px] uppercase tracking-wider text-white"
                    >
                      New
                    </span>
                  {:else if coverAction === "remove"}
                    <span
                      class="absolute top-2 left-2 px-1.5 py-0.5 rounded-md bg-black/65 text-[9px] uppercase tracking-wider text-white"
                    >
                      Removed
                    </span>
                  {/if}
                </div>
                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    onclick={chooseCover}
                    disabled={saving}
                    class="flex-1 flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[11px] text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 disabled:cursor-default"
                  >
                    <ImagePlus size={12} />
                    {artUrl || coverAction === "remove" ? "Choose cover" : "Add cover"}
                  </button>
                  {#if artUrl}
                    <button
                      type="button"
                      onclick={removeCover}
                      disabled={saving}
                      class="w-7 h-7 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex items-center justify-center text-[var(--muted)] hover:text-red-400 hover:border-red-400/50 transition disabled:opacity-50 shrink-0"
                      title="Remove cover"
                    >
                      <Trash2 size={12} />
                    </button>
                  {/if}
                  {#if coverAction !== "keep"}
                    <button
                      type="button"
                      onclick={resetCover}
                      disabled={saving}
                      class="w-7 h-7 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex items-center justify-center text-[var(--muted)] hover:text-[var(--accent)] hover:border-[var(--accent)]/50 transition disabled:opacity-50 shrink-0"
                      title="Revert cover"
                    >
                      <RotateCcw size={12} />
                    </button>
                  {/if}
                </div>
                {#if coverAction === "replace" && coverFileName}
                  <div class="text-[10px] text-[var(--muted)] truncate" title={coverFileName}>
                    New cover: {coverFileName}
                  </div>
                {:else if coverAction === "remove"}
                  <div class="text-[10px] text-[var(--muted)]">
                    The embedded cover will be removed when you save.
                  </div>
                {/if}
                {#if !single && coverAction !== "keep"}
                  <div class="text-[10px] text-[var(--muted)] leading-snug">
                    Applies to all {count} selected tracks.
                  </div>
                {/if}
                {#if coverError}
                  <div class="text-[10px] text-red-400 leading-snug">{coverError}</div>
                {/if}
              </div>

              <div class="space-y-2">
                {#if single}
                  <div class="text-xs font-medium leading-snug break-words">
                    {primary?.title || "Untitled"}
                  </div>
                  <div class="rounded-lg border border-[var(--border)] bg-[var(--bg)] divide-y divide-[var(--border)] text-[10px]">
                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                      <span class="text-[var(--muted)]">Duration</span>
                      <span class="text-[var(--text)] tabular-nums">{singleDuration}</span>
                    </div>
                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                      <span class="text-[var(--muted)] shrink-0">Format</span>
                      <span class="text-right text-[var(--text)] break-words">{formatSummary}</span>
                    </div>
                  </div>
                {:else}
                  <div class="text-xs font-medium leading-snug break-words">
                    {count} tracks selected
                  </div>
                  <div class="rounded-lg border border-[var(--border)] bg-[var(--bg)] divide-y divide-[var(--border)] text-[10px]">
                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                      <span class="text-[var(--muted)]">Duration</span>
                      <span class="text-[var(--text)] tabular-nums">{totalDuration}</span>
                    </div>
                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                      <span class="text-[var(--muted)]">Albums</span>
                      <span class="text-[var(--text)] tabular-nums">{albumCount}</span>
                    </div>
                    <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                      <span class="text-[var(--muted)]">Artists</span>
                      <span class="text-[var(--text)] tabular-nums">{artistCount}</span>
                    </div>
                  </div>
                {/if}

                <div class="rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1.5">
                  <div class="text-[9px] uppercase tracking-wider text-[var(--muted)] mb-0.5">
                    File
                  </div>
                  <div
                    class="text-[10px] text-[var(--text)]/80 break-all line-clamp-2"
                    title={tracks.map((track) => track.path).join("\n")}
                  >
                    {primary?.path}
                  </div>
                  {#if !single}
                    <div class="text-[10px] text-[var(--muted)] mt-0.5">
                      +{count - 1} more file{count - 1 === 1 ? "" : "s"}
                    </div>
                  {/if}
                </div>
              </div>

              <div class="rounded-xl border border-[var(--border)] bg-[var(--bg)] p-3 space-y-2">
                <div class="flex items-center gap-1.5 text-[11px] font-medium text-[var(--text)]">
                  <Sparkles size={13} class="text-[var(--accent)] shrink-0" />
                  Catalog lookup
                </div>
                <div class="text-[10px] text-[var(--muted)] leading-relaxed">
                  Find genres and a release year from the Deezer catalog.
                </div>
                <button
                  type="button"
                  onclick={lookupCatalog}
                  disabled={lookupLoading || saving || !canLookup}
                  class="w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--panel)] text-[11px] text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-50 disabled:cursor-default"
                >
                  {#if lookupLoading}
                    <LoaderCircle size={13} class="animate-spin" />
                    Looking up…
                  {:else}
                    <Search size={13} />
                    Look up genres & year
                  {/if}
                </button>
                {#if !canLookup}
                  <div class="text-[10px] text-[var(--muted)] leading-snug">
                    Available when the selected tracks share one album.
                  </div>
                {/if}
                {#if lookupMessage}
                  <div
                    class="rounded-md border border-emerald-400/25 bg-emerald-400/10 p-2 text-[10px] text-[var(--text)] leading-snug break-words"
                  >
                    {lookupMessage}
                    {#if lookupPrevious}
                      <button
                        type="button"
                        onclick={undoLookup}
                        class="block mt-1 text-[var(--accent)] hover:underline"
                      >
                        Undo lookup
                      </button>
                    {/if}
                  </div>
                {/if}
                {#if lookupError}
                  <div
                    class="rounded-md border border-red-400/25 bg-red-400/10 p-2 text-[10px] text-red-400 leading-snug break-words"
                  >
                    {lookupError}
                  </div>
                {/if}
              </div>

              <div
                class="flex items-start gap-2 rounded-xl border border-[var(--border)] p-2.5 text-[10px] leading-relaxed text-[var(--muted)]"
              >
                <Info size={13} class="mt-0.5 shrink-0" />
                <div>
                  Changes are written directly into the audio files. Other tags are preserved.
                  {#if !single}
                    Fields marked
                    <span class="text-[var(--text)]">Mixed</span> keep each track's original value
                    unless edited.
                  {/if}
                </div>
              </div>
            </aside>

            <div class="space-y-5 min-w-0">
              <section class="space-y-3">
                <div class="flex items-center gap-2 text-[10px] uppercase tracking-wider text-[var(--muted)]">
                  <span class="w-1 h-1 rounded-full bg-[var(--accent)]"></span>
                  Track
                </div>
                <div class="grid grid-cols-2 gap-3">
                  <label class="block col-span-2">
                    {@render fieldLabel("Title", "title", mixed.title)}
                    <input
                      bind:this={titleInput}
                      bind:value={title}
                      oninput={() => markTouched("title")}
                      class={inputClass(false)}
                      placeholder={mixed.title && !touched.title
                        ? "Mixed across tracks"
                        : "Track title"}
                    />
                  </label>
                  <label class="block">
                    {@render fieldLabel("Artist", "artist", mixed.artist)}
                    <input
                      bind:value={artist}
                      oninput={() => markTouched("artist")}
                      class={inputClass(false)}
                      placeholder={mixed.artist && !touched.artist
                        ? "Mixed across tracks"
                        : "Artist"}
                    />
                  </label>
                  <label class="block">
                    {@render fieldLabel("Album artist", "albumArtist", mixed.albumArtist)}
                    <input
                      bind:value={albumArtist}
                      oninput={() => markTouched("albumArtist")}
                      class={inputClass(false)}
                      placeholder={mixed.albumArtist && !touched.albumArtist
                        ? "Mixed across tracks"
                        : "Defaults to artist"}
                    />
                  </label>
                </div>
              </section>

              <section class="space-y-3">
                <div class="flex items-center gap-2 text-[10px] uppercase tracking-wider text-[var(--muted)]">
                  <span class="w-1 h-1 rounded-full bg-[var(--accent)]"></span>
                  Release
                </div>
                <div class="grid grid-cols-2 gap-3">
                  <label class="block col-span-2">
                    {@render fieldLabel("Album", "album", mixed.album)}
                    <input
                      bind:value={album}
                      oninput={() => markTouched("album")}
                      class={inputClass(false)}
                      placeholder={mixed.album && !touched.album
                        ? "Mixed across tracks"
                        : "Album"}
                    />
                  </label>
                  <div class="grid grid-cols-3 gap-3 col-span-2">
                    <label class="block">
                      {@render fieldLabel("Year", "year", mixed.year)}
                      <input
                        bind:value={year}
                        oninput={() => markTouched("year")}
                        class={inputClass(Boolean(yearError))}
                        inputmode="numeric"
                        aria-invalid={Boolean(yearError)}
                        placeholder={numberPlaceholder("year", mixed.year, "2024")}
                      />
                      {#if yearError}
                        <span class="block text-[10px] text-red-400 mt-1">{yearError}</span>
                      {/if}
                    </label>
                    <label class="block">
                      {@render fieldLabel("Track no.", "trackNumber", mixed.trackNumber)}
                      <input
                        bind:value={trackNumber}
                        oninput={() => markTouched("trackNumber")}
                        class={inputClass(Boolean(trackNumberError))}
                        inputmode="numeric"
                        aria-invalid={Boolean(trackNumberError)}
                        placeholder={numberPlaceholder("trackNumber", mixed.trackNumber, "1")}
                      />
                      {#if trackNumberError}
                        <span class="block text-[10px] text-red-400 mt-1">
                          {trackNumberError}
                        </span>
                      {/if}
                    </label>
                    <label class="block">
                      {@render fieldLabel("Disc no.", "discNumber", mixed.discNumber)}
                      <input
                        bind:value={discNumber}
                        oninput={() => markTouched("discNumber")}
                        class={inputClass(Boolean(discNumberError))}
                        inputmode="numeric"
                        aria-invalid={Boolean(discNumberError)}
                        placeholder={numberPlaceholder("discNumber", mixed.discNumber, "1")}
                      />
                      {#if discNumberError}
                        <span class="block text-[10px] text-red-400 mt-1">
                          {discNumberError}
                        </span>
                      {/if}
                    </label>
                  </div>
                </div>
              </section>

              <section class="space-y-2">
                <div class="flex items-center gap-2 text-[10px] uppercase tracking-wider text-[var(--muted)]">
                  <span class="w-1 h-1 rounded-full bg-[var(--accent)]"></span>
                  Tags
                </div>
                <div>
                  <div class="flex items-center justify-between gap-2 mb-1.5 min-h-4">
                    <span class="flex items-center gap-1.5 text-[11px] text-[var(--muted)]">
                      Genres
                      {#if mixedGenres && !touched.genres}
                        <span
                          class="px-1.5 py-px rounded bg-[var(--border)]/70 text-[9px] uppercase tracking-wider text-[var(--muted)]"
                        >
                          Mixed
                        </span>
                      {/if}
                    </span>
                    {#if touched.genres}
                      <button
                        type="button"
                        onclick={() => resetField("genres")}
                        class="flex items-center gap-1 text-[10px] text-[var(--muted)] hover:text-[var(--accent)] transition"
                        title="Revert genres"
                      >
                        <RotateCcw size={10} />
                        Reset
                      </button>
                    {/if}
                  </div>
                  <div class="flex items-stretch gap-2">
                    <div
                      class="flex-1 min-w-0 rounded-lg bg-[var(--bg)] border px-2 py-1.5 transition focus-within:border-[var(--accent)] focus-within:ring-2 focus-within:ring-[var(--accent)]/15 {mixedGenres &&
                      !touched.genres
                        ? 'border-dashed border-[var(--border)]'
                        : 'border-[var(--border)]'}"
                    >
                      <div class="flex flex-wrap items-center gap-1.5">
                        {#each genres as name, index (name.toLowerCase())}
                          <span
                            class="inline-flex items-center gap-1 rounded-md bg-[var(--accent)]/15 text-[var(--accent)] px-2 py-0.5 text-[11px]"
                          >
                            {name}
                            <button
                              type="button"
                              onclick={() => removeGenre(index)}
                              class="hover:brightness-125 transition"
                              title="Remove {name}"
                            >
                              <X size={11} />
                            </button>
                          </span>
                        {/each}
                        <input
                          bind:value={genreInput}
                          onkeydown={handleGenreKeydown}
                          onblur={commitGenreInput}
                          aria-label="Add genre"
                          class="flex-1 min-w-[7rem] bg-transparent text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none py-1"
                          placeholder={mixedGenres && !touched.genres
                            ? "Mixed — add to replace"
                            : genres.length > 0
                              ? "Add another genre…"
                              : "Add genres…"}
                        />
                      </div>
                    </div>
                    <button
                      type="button"
                      onclick={() => addGenre(genreInput)}
                      disabled={!genreInput.trim()}
                      class="flex items-center gap-1 px-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-xs text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40 disabled:cursor-default shrink-0"
                    >
                      <Plus size={12} />
                      Add
                    </button>
                  </div>
                  <div class="text-[10px] text-[var(--muted)] mt-1.5">
                    Add multiple genres — press Enter or comma to add one, or separate several with
                    commas.
                  </div>
                  {#if mixedGenres && !touched.genres}
                    <div class="text-[10px] text-[var(--muted)] mt-1">
                      Genres differ across selected tracks. Editing them replaces the genres for
                      every selected track.
                    </div>
                  {/if}
                  {#if availableGenreSuggestions.length > 0}
                    <div class="flex flex-wrap items-center gap-1.5 mt-2">
                      <span class="text-[10px] uppercase tracking-wider text-[var(--muted)]">
                        Suggestions
                      </span>
                      {#each availableGenreSuggestions as suggestion (suggestion)}
                        <button
                          type="button"
                          onmousedown={(e) => e.preventDefault()}
                          onclick={() => addGenre(suggestion)}
                          class="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md border border-[var(--border)] bg-[var(--bg)] text-[10px] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)]/60 transition"
                        >
                          <Plus size={10} />
                          {suggestion}
                        </button>
                      {/each}
                    </div>
                  {/if}
                </div>
              </section>
            </div>
          </div>

          {#if saveError}
            <div
              class="rounded-xl border border-red-400/30 bg-red-400/10 px-3 py-2.5 text-[11px] text-red-400"
            >
              <div class="flex items-start gap-2">
                <TriangleAlert size={14} class="shrink-0 mt-0.5" />
                <div class="min-w-0 break-words">{saveError}</div>
              </div>
              {#if failures.length > 0}
                <div class="mt-2 max-h-28 overflow-y-auto space-y-1 pl-6">
                  {#each failures as failure (failure.path)}
                    <div class="text-[10px] text-red-300/90 break-words">
                      <span class="text-[var(--text)]">{failure.title}:</span>
                      {failure.error}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        </div>
      </div>

      <div class="border-t border-[var(--border)] px-5 py-3 shrink-0">
        {#if confirmDiscard}
          <div
            class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-red-400/30 bg-red-400/10 px-3.5 py-2.5"
          >
            <div class="flex items-start gap-2 min-w-0">
              <TriangleAlert size={15} class="text-red-400 shrink-0 mt-0.5" />
              <div class="min-w-0">
                <div class="text-xs text-[var(--text)]">Discard unsaved changes?</div>
                <div class="text-[11px] text-[var(--muted)]">
                  Your edits to {single ? "this track" : `${count} tracks`} will be lost.
                </div>
              </div>
            </div>
            <div class="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onclick={() => (confirmDiscard = false)}
                class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
              >
                Keep editing
              </button>
              <button
                type="button"
                onclick={discardAndClose}
                class="px-3 py-1.5 rounded-lg text-xs font-medium bg-red-500/20 text-red-400 hover:bg-red-500/30 transition"
              >
                Discard
              </button>
            </div>
          </div>
        {:else}
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="text-[11px] text-[var(--muted)] min-w-0">
              {#if saving}
                Saving metadata…
              {:else if hasFieldErrors}
                <span class="text-red-400">Fix highlighted fields to continue.</span>
              {:else if hasChanges}
                {changedFieldCount} field{changedFieldCount === 1 ? "" : "s"} changed ·
                <kbd class="px-1 py-0.5 rounded border border-[var(--border)] bg-[var(--bg)] text-[10px]">Ctrl</kbd>
                +
                <kbd class="px-1 py-0.5 rounded border border-[var(--border)] bg-[var(--bg)] text-[10px]">Enter</kbd>
                to save
              {:else}
                No unsaved changes · <kbd class="px-1 py-0.5 rounded border border-[var(--border)] bg-[var(--bg)] text-[10px]">Esc</kbd>
                to close
              {/if}
            </div>
            <div class="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onclick={attemptClose}
                disabled={saving}
                class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                onclick={resetAll}
                disabled={saving || !hasChanges}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition disabled:opacity-50 disabled:cursor-default"
              >
                <RotateCcw size={12} />
                Reset
              </button>
              <button
                type="button"
                onclick={save}
                disabled={saving || !hasChanges || hasFieldErrors}
                class="flex items-center gap-1.5 px-3.5 py-2 rounded-lg text-xs font-medium bg-[var(--accent)] text-white hover:brightness-110 transition disabled:opacity-50 disabled:cursor-default"
              >
                {#if saving}
                  <LoaderCircle size={13} class="animate-spin" />
                  Saving…
                {:else}
                  Save {single ? "changes" : `${count} tracks`}
                {/if}
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<FolderPicker
  open={coverPickerOpen}
  mode="image"
  initial={primary?.path ? primary.path.split(/[\\/]/).slice(0, -1).join("/") : ""}
  onSelect={handleCoverPicked}
  onCancel={() => (coverPickerOpen = false)}
/>
