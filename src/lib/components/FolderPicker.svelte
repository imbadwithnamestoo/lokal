<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Folder from "lucide-svelte/icons/folder";
  import FolderOpen from "lucide-svelte/icons/folder-open";
  import FileImage from "lucide-svelte/icons/file-image";
  import ChevronUp from "lucide-svelte/icons/chevron-up";
  import Home from "lucide-svelte/icons/house";
  import Music from "lucide-svelte/icons/music";
  import X from "lucide-svelte/icons/x";
  import Check from "lucide-svelte/icons/check";

  type FolderEntry = { name: string; path: string };
  type FileEntry = { name: string; path: string; size: number };
  type FolderListing = {
    path: string;
    parent: string | null;
    home: string;
    music: string;
    dirs: FolderEntry[];
    files: FileEntry[];
  };

  let {
    open,
    initial = "",
    mode = "folder",
    onSelect,
    onCancel,
  }: {
    open: boolean;
    initial?: string;
    mode?: "folder" | "image";
    onSelect: (path: string) => void;
    onCancel: () => void;
  } = $props();

  let listing = $state<FolderListing | null>(null);
  let loading = $state(false);
  let error = $state("");
  let selectedFile = $state<string | null>(null);

  let isImageMode = $derived(mode === "image");
  let dialogTitle = $derived(isImageMode ? "Choose cover image" : "Choose music folder");

  async function load(path: string | null) {
    loading = true;
    error = "";
    selectedFile = null;
    try {
      listing = await invoke<FolderListing>("list_subdirs", {
        path,
        files: isImageMode,
      });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  let lastRequested = "";
  $effect(() => {
    if (open) {
      const key = `${mode}:${initial ?? ""}`;
      if (key !== lastRequested || !listing) {
        lastRequested = key;
        void load(initial || null);
      }
    } else {
      lastRequested = "";
      listing = null;
      error = "";
      selectedFile = null;
    }
  });

  function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function confirmSelection() {
    if (isImageMode) {
      if (selectedFile) onSelect(selectedFile);
      return;
    }
    if (listing) onSelect(listing.path);
  }

  let canConfirm = $derived(isImageMode ? Boolean(selectedFile) : Boolean(listing));
</script>

{#if open}
  <div
    class="fixed inset-0 z-[120] flex items-center justify-center bg-black/60 backdrop-blur-sm"
    onclick={onCancel}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      class="w-[34rem] max-w-[calc(100vw-2rem)] h-[30rem] max-h-[calc(100vh-3rem)] rounded-xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl flex flex-col overflow-hidden"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === "Escape") onCancel();
        e.stopPropagation();
      }}
    >
      <div class="flex items-center justify-between px-4 py-3 border-b border-[var(--border)] shrink-0">
        <div class="text-sm font-semibold">{dialogTitle}</div>
        <button
          onclick={onCancel}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
          title="Close"
        >
          <X size={15} />
        </button>
      </div>

      <div class="px-4 pt-3 pb-2 shrink-0 space-y-2">
        <div class="flex items-center gap-1.5">
          <button
            onclick={() => listing?.parent && load(listing.parent)}
            disabled={!listing?.parent || loading}
            class="w-7 h-7 rounded-md flex items-center justify-center border border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40 shrink-0"
            title="Up one folder"
          >
            <ChevronUp size={14} />
          </button>
          <button
            onclick={() => load(null)}
            disabled={loading}
            class="flex items-center gap-1.5 px-2.5 h-7 rounded-md border border-[var(--border)] text-[11px] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40 shrink-0"
          >
            <Home size={12} />
            Home
          </button>
          <button
            onclick={() => listing && load(listing.music)}
            disabled={loading || !listing}
            class="flex items-center gap-1.5 px-2.5 h-7 rounded-md border border-[var(--border)] text-[11px] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)] transition disabled:opacity-40 shrink-0"
          >
            <Music size={12} />
            Music
          </button>
          <div
            class="flex-1 min-w-0 text-[11px] text-[var(--muted)] font-mono truncate text-right"
            title={listing?.path ?? ""}
          >
            {listing?.path ?? "…"}
          </div>
        </div>
      </div>

      <div class="flex-1 min-h-0 overflow-y-auto px-4 pb-2">
        {#if loading && !listing}
          <div class="text-xs text-[var(--muted)] py-8 text-center">
            {isImageMode ? "Loading images…" : "Loading folders…"}
          </div>
        {:else if error}
          <div class="text-xs text-red-400 py-8 text-center break-words">{error}</div>
        {:else if listing && listing.dirs.length === 0 && listing.files.length === 0}
          <div class="text-xs text-[var(--muted)] py-8 text-center">
            {isImageMode ? "No subfolders or images here." : "No subfolders here."}
          </div>
        {:else if listing}
          <div class="space-y-0.5">
            {#each listing.dirs as dir (dir.path)}
              <button
                onclick={() => load(dir.path)}
                class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-xs text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
              >
                <Folder size={14} class="text-[var(--muted)] shrink-0" />
                <span class="truncate">{dir.name}</span>
              </button>
            {/each}
            {#if isImageMode}
              {#each listing.files as file (file.path)}
                <button
                  onclick={() => (selectedFile = file.path)}
                  ondblclick={() => onSelect(file.path)}
                  class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left text-xs transition {selectedFile ===
                  file.path
                    ? 'bg-[var(--accent)]/15 text-[var(--accent)]'
                    : 'text-[var(--text)] hover:bg-[var(--panel-hover)]'}"
                >
                  <FileImage size={14} class="text-[var(--muted)] shrink-0" />
                  <span class="truncate flex-1">{file.name}</span>
                  <span class="text-[10px] text-[var(--muted)] tabular-nums shrink-0">
                    {formatSize(file.size)}
                  </span>
                </button>
              {/each}
            {/if}
          </div>
        {/if}
      </div>

      <div class="px-4 py-3 border-t border-[var(--border)] flex items-center gap-2 shrink-0">
        <div class="flex-1 min-w-0 flex items-center gap-1.5 text-[11px] text-[var(--muted)]">
          {#if isImageMode}
            <FileImage size={13} class="shrink-0" />
            <span class="truncate font-mono" title={selectedFile ?? listing?.path ?? ""}>
              {selectedFile ?? listing?.path ?? "—"}
            </span>
          {:else}
            <FolderOpen size={13} class="shrink-0" />
            <span class="truncate font-mono" title={listing?.path ?? ""}>{listing?.path ?? "—"}</span>
          {/if}
        </div>
        <button
          onclick={onCancel}
          class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
        >
          Cancel
        </button>
        <button
          onclick={confirmSelection}
          disabled={!canConfirm}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-40 disabled:cursor-default"
        >
          <Check size={13} />
          {isImageMode ? "Use this image" : "Select folder"}
        </button>
      </div>
    </div>
  </div>
{/if}
