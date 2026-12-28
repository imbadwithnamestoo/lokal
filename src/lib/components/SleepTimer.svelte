<script lang="ts">
  import Moon from "lucide-svelte/icons/moon";
  import {
    SLEEP_FADE_OPTIONS,
    cancelSleepTimer,
    formatSleepRemaining,
    setSleepFadeSecs,
    sleepTimerState,
    startSleepTimer,
  } from "../sleepTimer.svelte";

  const presets = [
    { minutes: 15, label: "15 min" },
    { minutes: 30, label: "30 min" },
    { minutes: 45, label: "45 min" },
    { minutes: 60, label: "1 hour" },
    { minutes: 90, label: "1.5 hours" },
    { minutes: 120, label: "2 hours" },
  ];

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let customMinutes = $state<number | undefined>(undefined);

  let customValid = $derived(
    typeof customMinutes === "number" &&
      Number.isFinite(customMinutes) &&
      customMinutes >= 1 &&
      customMinutes <= 720
  );

  function choosePreset(minutes: number) {
    startSleepTimer(minutes);
    open = false;
  }

  function chooseCustom() {
    if (!customValid || typeof customMinutes !== "number") return;
    startSleepTimer(customMinutes);
    open = false;
  }

  function cancel() {
    cancelSleepTimer();
    open = false;
  }

  $effect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        open = false;
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown, true);
    };
  });
</script>

<div bind:this={root} class="relative shrink-0">
  <button
    type="button"
    onclick={() => (open = !open)}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-label={sleepTimerState.active ? "Sleep timer active" : "Set sleep timer"}
    title={sleepTimerState.active
      ? sleepTimerState.fading
        ? "Fading out for sleep timer"
        : `Sleep timer: ${formatSleepRemaining(sleepTimerState.remainingMs)} remaining`
      : "Sleep timer"}
    class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs border transition {sleepTimerState.active
      ? 'bg-[var(--accent)]/20 border-[var(--accent)] text-[var(--accent)]'
      : 'bg-[var(--bg)] border-[var(--border)] text-[var(--muted)] hover:text-[var(--text)]'}"
  >
    <Moon size={14} class={sleepTimerState.fading ? "animate-pulse" : ""} />
    {#if sleepTimerState.active}
      <span class="tabular-nums">
        {sleepTimerState.fading
          ? "Fading…"
          : formatSleepRemaining(sleepTimerState.remainingMs)}
      </span>
    {/if}
  </button>

  {#if open}
    <div
      role="dialog"
      aria-label="Sleep timer"
      class="absolute bottom-full right-0 z-50 mb-3 w-72 rounded-xl border border-[var(--border)] bg-[var(--panel)] p-3 shadow-2xl"
    >
      <div class="flex items-center gap-2 mb-3">
        <Moon size={14} class="text-[var(--accent)]" />
        <div class="text-xs font-semibold">Sleep timer</div>
      </div>

      {#if sleepTimerState.active}
        <div class="rounded-lg border border-[var(--border)] bg-[var(--bg)] p-3 mb-3">
          <div class="flex items-center justify-between gap-3">
            <div class="min-w-0">
              <div class="text-[10px] uppercase tracking-wider text-[var(--muted)]">
                {sleepTimerState.fading ? "Fading out" : "Stops in"}
              </div>
              <div class="mt-0.5 text-2xl font-semibold tabular-nums leading-tight">
                {formatSleepRemaining(sleepTimerState.remainingMs)}
              </div>
            </div>
            <button
              type="button"
              onclick={cancel}
              class="px-2.5 py-1.5 rounded-md border border-[var(--border)] bg-[var(--panel)] text-xs text-[var(--muted)] hover:text-[var(--text)] hover:border-red-400/60 hover:text-red-400 transition shrink-0"
            >
              Cancel
            </button>
          </div>
          {#if sleepTimerState.fading}
            <div class="mt-2 text-[10px] leading-snug text-[var(--muted)]">
              Fading out now. Cancel to restore volume and keep playing.
            </div>
          {:else if sleepTimerState.fadeSecs > 0}
            <div class="mt-2 text-[10px] leading-snug text-[var(--muted)]">
              Audio fades over the final {sleepTimerState.fadeSecs} seconds before stopping.
            </div>
          {/if}
        </div>
      {/if}

      <div class="text-[10px] uppercase tracking-wider text-[var(--muted)] mb-1.5">
        Set timer
      </div>
      <div class="grid grid-cols-3 gap-1.5">
        {#each presets as preset}
          <button
            type="button"
            onclick={() => choosePreset(preset.minutes)}
            class="px-2 py-1.5 rounded-md border text-xs transition {sleepTimerState.active &&
            sleepTimerState.totalMs === preset.minutes * 60_000
              ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)]'
              : 'border-[var(--border)] bg-[var(--bg)] text-[var(--text)] hover:border-[var(--accent)]/60 hover:bg-[var(--panel-hover)]'}"
          >
            {preset.label}
          </button>
        {/each}
      </div>

      <div class="mt-2 flex items-center gap-1.5">
        <input
          type="number"
          min="1"
          max="720"
          step="1"
          bind:value={customMinutes}
          onkeydown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              chooseCustom();
            }
          }}
          placeholder="Custom minutes"
          aria-label="Custom sleep timer minutes"
          class="flex-1 min-w-0 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1.5 text-xs text-[var(--text)] placeholder:text-[var(--muted)] outline-none focus:border-[var(--accent)]"
        />
        <button
          type="button"
          onclick={chooseCustom}
          disabled={!customValid}
          class="px-3 py-1.5 rounded-md bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition disabled:opacity-40 disabled:hover:brightness-100 shrink-0"
        >
          Set
        </button>
      </div>

      <div class="mt-3 pt-3 border-t border-[var(--border)]">
        <div class="flex items-center justify-between mb-1.5">
          <span class="text-[11px] text-[var(--muted)]">Fade out</span>
          <span class="text-[10px] text-[var(--muted)]">
            {sleepTimerState.fadeSecs === 0 ? "Hard stop" : `Last ${sleepTimerState.fadeSecs}s`}
          </span>
        </div>
        <div class="grid grid-cols-6 gap-1">
          {#each SLEEP_FADE_OPTIONS as secs}
            <button
              type="button"
              onclick={() => setSleepFadeSecs(secs)}
              disabled={sleepTimerState.fading}
              aria-pressed={sleepTimerState.fadeSecs === secs}
              class="px-1 py-1.5 rounded-md border text-[11px] transition disabled:opacity-50 {sleepTimerState.fadeSecs ===
              secs
                ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)]'
                : 'border-[var(--border)] bg-[var(--bg)] text-[var(--muted)] hover:text-[var(--text)] hover:border-[var(--accent)]/60'}"
            >
              {secs === 0 ? "Off" : `${secs}s`}
            </button>
          {/each}
        </div>
        <div class="mt-2 text-[10px] leading-snug text-[var(--muted)]">
          Fades smoothly before stopping. Your volume returns to normal for the next track.
        </div>
      </div>
    </div>
  {/if}
</div>
