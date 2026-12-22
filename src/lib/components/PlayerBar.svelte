<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Track } from "../types";
  import { formatDuration } from "../mock";
  import Shuffle from "lucide-svelte/icons/shuffle";
  import SkipBack from "lucide-svelte/icons/skip-back";
  import Play from "lucide-svelte/icons/play";
  import Pause from "lucide-svelte/icons/pause";
  import SkipForward from "lucide-svelte/icons/skip-forward";
  import Repeat from "lucide-svelte/icons/repeat";
  import Repeat1 from "lucide-svelte/icons/repeat-1";
  import Square from "lucide-svelte/icons/square";
  import Volume2 from "lucide-svelte/icons/volume-2";
  import ListMusic from "lucide-svelte/icons/list-music";

  let {
    track,
    coverUrl,
    playing = $bindable(false),
    queueOpen = $bindable(false),
    shuffle = $bindable(false),
    repeat = $bindable<"off" | "all" | "one">("off"),
    onToggleShuffle,
    onPrev,
    onNext,
  }: {
    track: Track | null;
    coverUrl: string | null;
    playing?: boolean;
    queueOpen?: boolean;
    shuffle?: boolean;
    repeat?: "off" | "all" | "one";
    onToggleShuffle?: () => void;
    onPrev?: () => void;
    onNext?: () => void;
  } = $props();

  let progress = $state(0);
  let volume = $state(75);
  let dragging = $state(false);
  let switching = false;

  $effect(() => {
    track?.id;
    progress = 0;
  });

  $effect(() => {
    invoke("set_volume", { volume: volume / 100 }).catch(() => {});
  });

  $effect(() => {
    if (!playing || !track) return;
    const interval = setInterval(async () => {
      if (dragging || switching) return;
      try {
        const pos = await invoke<number>("get_position");
        progress = pos;
        const done = await invoke<boolean>("is_finished");
        if (done && playing) {
          switching = true;
          if (repeat === "one") {
            await invoke("seek_audio", { secs: 0 });
            await invoke("play_track", { path: track.path });
            playing = true;
          } else if (onNext) {
            onNext();
          } else {
            playing = false;
          }
          setTimeout(() => (switching = false), 300);
        }
      } catch {}
    }, 250);
    return () => clearInterval(interval);
  });

  async function togglePlay() {
    if (!track) return;
    if (progress === 0) {
      await invoke("play_track", { path: track.path });
      await invoke("set_volume", { volume: volume / 100 });
      playing = true;
    } else {
      const paused = await invoke<boolean>("toggle_pause");
      playing = !paused;
    }
  }

  function handleSeek(e: Event) {
    if (!track) return;
    const secs = Math.floor(Number((e.currentTarget as HTMLInputElement).value));
    progress = secs;
    dragging = false;
    invoke("seek_audio", { secs });
  }

  function cycleRepeat() {
    repeat = repeat === "off" ? "all" : repeat === "all" ? "one" : "off";
  }
</script>

<footer class="h-20 bg-[var(--panel)] border-t border-[var(--border)] px-4 grid grid-cols-[1fr_2fr_1fr] items-center gap-4 shrink-0">
  <div class="flex items-center gap-3 min-w-0">
    <div class="w-12 h-12 rounded-lg bg-gradient-to-br from-zinc-700 to-zinc-900 border border-[var(--border)] flex items-center justify-center overflow-hidden shrink-0">
      {#if coverUrl}
        <img src={coverUrl} alt="" class="w-full h-full object-cover" />
      {:else}
        <span class="text-lg opacity-40">♪</span>
      {/if}
    </div>
    <div class="min-w-0">
      <div class="text-sm font-medium truncate">{track ? track.title : "No track selected"}</div>
      <div class="text-xs text-[var(--muted)] truncate">{track ? track.artist : "—"}</div>
    </div>
  </div>

  <div class="flex flex-col items-center gap-1.5 w-full max-w-xl mx-auto">
    <div class="flex items-center gap-4">
      <button
        disabled={!track}
        onclick={() => onToggleShuffle?.()}
        class="transition disabled:opacity-30 {shuffle
          ? 'text-[var(--accent)]'
          : 'text-[var(--muted)] hover:text-[var(--text)]'}"
        title="Shuffle"
      >
        <Shuffle size={15} />
      </button>
      <button
        disabled={!track}
        onclick={() => invoke("stop_audio").then(() => { playing = false; progress = 0; })}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Stop"
      >
        <Square size={14} />
      </button>
      <button
        disabled={!track}
        onclick={() => onPrev?.()}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Previous"
      >
        <SkipBack size={17} />
      </button>
      <button
        disabled={!track}
        onclick={togglePlay}
        class="w-9 h-9 rounded-full bg-[var(--accent)] text-white flex items-center justify-center hover:brightness-110 transition disabled:opacity-30"
      >
        {#if playing}
          <Pause size={16} fill="currentColor" />
        {:else}
          <Play size={16} fill="currentColor" class="ml-0.5" />
        {/if}
      </button>
      <button
        disabled={!track}
        onclick={() => onNext?.()}
        class="text-[var(--muted)] hover:text-[var(--text)] transition disabled:opacity-30"
        title="Next"
      >
        <SkipForward size={17} />
      </button>
      <button
        disabled={!track}
        onclick={cycleRepeat}
        class="transition disabled:opacity-30 {repeat !== 'off'
          ? 'text-[var(--accent)]'
          : 'text-[var(--muted)] hover:text-[var(--text)]'}"
        title="Repeat: {repeat}"
      >
        {#if repeat === "one"}
          <Repeat1 size={15} />
        {:else}
          <Repeat size={15} />
        {/if}
      </button>
    </div>

    <div class="w-full flex items-center gap-2 text-[11px] text-[var(--muted)]">
      <span>{formatDuration(Math.floor(progress))}</span>
      <input
        type="range"
        min="0"
        max={Math.max(track?.duration_secs ?? 1, 1)}
        step="1"
        value={progress}
        disabled={!track}
        onmousedown={() => (dragging = true)}
        oninput={(e) => {
          dragging = true;
          progress = Number((e.currentTarget as HTMLInputElement).value);
        }}
        onchange={handleSeek}
        class="flex-1 accent-[var(--accent)] disabled:opacity-30"
      />
      <span>{formatDuration(track?.duration_secs ?? 0)}</span>
    </div>
  </div>

  <div class="flex items-center gap-3 justify-end">
    <button
      onclick={() => (queueOpen = !queueOpen)}
      class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs border transition {queueOpen
        ? 'bg-[var(--accent)]/20 border-[var(--accent)] text-[var(--accent)]'
        : 'bg-[var(--bg)] border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
    >
      <ListMusic size={14} />
      Queue
    </button>
    <Volume2 size={15} class="text-[var(--muted)] shrink-0" />
    <input
      type="range"
      min="0"
      max="100"
      bind:value={volume}
      class="w-20 accent-[var(--accent)]"
    />
  </div>
</footer>