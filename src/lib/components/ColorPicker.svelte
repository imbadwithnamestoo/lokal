<script lang="ts">
  import X from "lucide-svelte/icons/x";
  import Check from "lucide-svelte/icons/check";

  let {
    open,
    value,
    onPreview,
    onApply,
    onCancel,
  }: {
    open: boolean;
    value: string;
    onPreview: (hex: string) => void;
    onApply: (hex: string) => void | Promise<void>;
    onCancel: () => void;
  } = $props();

  const HEX_RE = /^#[0-9a-fA-F]{6}$/;

  function clamp(n: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, n));
  }

  function normalizeHex(input: string): string | null {
    const trimmed = input.trim();
    const withHash = trimmed.startsWith("#") ? trimmed : `#${trimmed}`;
    return HEX_RE.test(withHash) ? withHash.toLowerCase() : null;
  }

  function hexToRgb(hex: string): [number, number, number] {
    const clean = hex.replace("#", "");
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
    ];
  }

  function rgbToHex(r: number, g: number, b: number): string {
    const toByte = (n: number) =>
      Math.round(clamp(n, 0, 255))
        .toString(16)
        .padStart(2, "0");
    return `#${toByte(r)}${toByte(g)}${toByte(b)}`;
  }

  function rgbToHsv(r: number, g: number, b: number): [number, number, number] {
    const rn = r / 255;
    const gn = g / 255;
    const bn = b / 255;
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const delta = max - min;
    let h = 0;
    if (delta > 0) {
      if (max === rn) h = ((gn - bn) / delta) % 6;
      else if (max === gn) h = (bn - rn) / delta + 2;
      else h = (rn - gn) / delta + 4;
      h *= 60;
      if (h < 0) h += 360;
    }
    return [h, max === 0 ? 0 : delta / max, max];
  }

  function hsvToRgb(h: number, s: number, v: number): [number, number, number] {
    const c = v * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = v - c;
    let r = 0;
    let g = 0;
    let b = 0;
    if (h < 60) [r, g, b] = [c, x, 0];
    else if (h < 120) [r, g, b] = [x, c, 0];
    else if (h < 180) [r, g, b] = [0, c, x];
    else if (h < 240) [r, g, b] = [0, x, c];
    else if (h < 300) [r, g, b] = [x, 0, c];
    else [r, g, b] = [c, 0, x];
    return [(r + m) * 255, (g + m) * 255, (b + m) * 255];
  }

  let hue = $state(0);
  let saturation = $state(0);
  let brightness = $state(1);
  let hexInput = $state("#7c5cff");
  let hexError = $state("");
  let wasOpen = false;

  let svEl: HTMLDivElement | undefined = $state();
  let hueEl: HTMLDivElement | undefined = $state();

  let currentHex = $derived(rgbToHex(...hsvToRgb(hue, saturation, brightness)));
  let currentHueColor = $derived(`hsl(${Math.round(hue)} 100% 50%)`);

  function setFromHex(hex: string, syncInput = true) {
    const clean = normalizeHex(hex);
    if (!clean) return;
    const [r, g, b] = hexToRgb(clean);
    const [h, s, v] = rgbToHsv(r, g, b);
    if (s > 0 || v > 0) hue = h;
    saturation = s;
    brightness = v;
    if (syncInput) hexInput = clean;
  }

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true;
      hexError = "";
      setFromHex(value, true);
      requestAnimationFrame(() => svEl?.focus());
    } else if (!open) {
      wasOpen = false;
      hexError = "";
    }
  });

  function emitPreview() {
    const hex = currentHex;
    hexInput = hex;
    hexError = "";
    onPreview(hex);
  }

  function updateSvFromPointer(e: PointerEvent) {
    const el = svEl;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    saturation = clamp((e.clientX - rect.left) / Math.max(rect.width, 1), 0, 1);
    brightness = clamp(1 - (e.clientY - rect.top) / Math.max(rect.height, 1), 0, 1);
    emitPreview();
  }

  function updateHueFromPointer(e: PointerEvent) {
    const el = hueEl;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    hue = clamp((e.clientX - rect.left) / Math.max(rect.width, 1), 0, 1) * 360;
    emitPreview();
  }

  function handleSvKeydown(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.08 : 0.02;
    let handled = true;
    if (e.key === "ArrowLeft") saturation = clamp(saturation - step, 0, 1);
    else if (e.key === "ArrowRight") saturation = clamp(saturation + step, 0, 1);
    else if (e.key === "ArrowUp") brightness = clamp(brightness + step, 0, 1);
    else if (e.key === "ArrowDown") brightness = clamp(brightness - step, 0, 1);
    else handled = false;
    if (handled) {
      e.preventDefault();
      emitPreview();
    }
  }

  function handleHueKeydown(e: KeyboardEvent) {
    const step = e.shiftKey ? 10 : 2;
    let handled = true;
    if (e.key === "ArrowLeft" || e.key === "ArrowDown") hue = clamp(hue - step, 0, 360);
    else if (e.key === "ArrowRight" || e.key === "ArrowUp") hue = clamp(hue + step, 0, 360);
    else handled = false;
    if (handled) {
      e.preventDefault();
      emitPreview();
    }
  }

  function handleHexInput() {
    const normalized = normalizeHex(hexInput);
    if (normalized) {
      hexError = "";
      setFromHex(normalized, false);
      onPreview(normalized);
    } else {
      hexError = hexInput.trim() ? "Enter a 6-digit hex color." : "";
    }
  }

  function resetHexInput() {
    hexInput = currentHex;
    hexError = "";
  }

  async function apply() {
    const clean = normalizeHex(hexInput) ?? currentHex;
    hexInput = clean;
    await onApply(clean);
  }
</script>

{#if open}
  <div
    class="fixed inset-0 z-[110] flex items-center justify-center bg-black/55 backdrop-blur-sm p-4"
    onclick={onCancel}
    role="presentation"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="color-picker-title"
      tabindex="-1"
      class="w-[21rem] max-w-[calc(100vw-2rem)] rounded-xl bg-[var(--panel)] border border-[var(--border)] shadow-2xl overflow-hidden"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          onCancel();
          return;
        }
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          e.stopPropagation();
          void apply();
          return;
        }
        e.stopPropagation();
      }}
    >
      <div class="flex items-center justify-between px-4 py-3 border-b border-[var(--border)]">
        <div class="flex items-center gap-2 min-w-0">
          <span
            class="w-4 h-4 rounded-full border border-white/20 shrink-0"
            style="background: {currentHex};"
          ></span>
          <div id="color-picker-title" class="text-sm font-semibold">Custom accent color</div>
        </div>
        <button
          type="button"
          onclick={onCancel}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
          title="Close"
        >
          <X size={15} />
        </button>
      </div>

      <div class="p-4 space-y-4">
        <div
          bind:this={svEl}
          role="slider"
          tabindex="0"
          aria-label="Saturation and brightness"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(brightness * 100)}
          aria-valuetext={currentHex}
          class="relative h-40 w-full rounded-lg overflow-hidden cursor-crosshair touch-none outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--panel)]"
          style="background: {currentHueColor};"
          onpointerdown={(e) => {
            e.preventDefault();
            svEl?.setPointerCapture(e.pointerId);
            updateSvFromPointer(e);
          }}
          onpointermove={(e) => {
            if (svEl?.hasPointerCapture(e.pointerId)) updateSvFromPointer(e);
          }}
          onpointerup={(e) => {
            if (svEl?.hasPointerCapture(e.pointerId)) svEl.releasePointerCapture(e.pointerId);
          }}
          onpointercancel={(e) => {
            if (svEl?.hasPointerCapture(e.pointerId)) svEl.releasePointerCapture(e.pointerId);
          }}
          onkeydown={handleSvKeydown}
        >
          <div
            class="absolute inset-0 pointer-events-none"
            style="background: linear-gradient(to right, #fff, rgba(255,255,255,0));"
          ></div>
          <div
            class="absolute inset-0 pointer-events-none"
            style="background: linear-gradient(to top, #000, rgba(0,0,0,0));"
          ></div>
          <div
            class="absolute w-4 h-4 rounded-full border-2 border-white shadow-[0_0_0_1px_rgba(0,0,0,0.4),0_2px_6px_rgba(0,0,0,0.35)] -translate-x-1/2 -translate-y-1/2 pointer-events-none"
            style="left: {saturation * 100}%; top: {(1 - brightness) * 100}%; background: {currentHex};"
          ></div>
        </div>

        <div class="space-y-1.5">
          <div
            bind:this={hueEl}
            role="slider"
            tabindex="0"
            aria-label="Hue"
            aria-valuemin={0}
            aria-valuemax={360}
            aria-valuenow={Math.round(hue)}
            class="relative h-4 rounded-full cursor-pointer touch-none outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--panel)]"
            style="background: linear-gradient(to right, #ff0000 0%, #ffff00 17%, #00ff00 33%, #00ffff 50%, #0000ff 67%, #ff00ff 83%, #ff0000 100%);"
            onpointerdown={(e) => {
              e.preventDefault();
              hueEl?.setPointerCapture(e.pointerId);
              updateHueFromPointer(e);
            }}
            onpointermove={(e) => {
              if (hueEl?.hasPointerCapture(e.pointerId)) updateHueFromPointer(e);
            }}
            onpointerup={(e) => {
              if (hueEl?.hasPointerCapture(e.pointerId)) hueEl.releasePointerCapture(e.pointerId);
            }}
            onpointercancel={(e) => {
              if (hueEl?.hasPointerCapture(e.pointerId)) hueEl.releasePointerCapture(e.pointerId);
            }}
            onkeydown={handleHueKeydown}
          >
            <div
              class="absolute top-1/2 w-5 h-5 rounded-full border-2 border-white shadow-[0_0_0_1px_rgba(0,0,0,0.35),0_2px_6px_rgba(0,0,0,0.35)] -translate-x-1/2 -translate-y-1/2 pointer-events-none"
              style="left: {(hue / 360) * 100}%; background: {currentHueColor};"
            ></div>
          </div>
        </div>

        <div class="grid grid-cols-[auto_1fr] gap-3 items-start">
          <div
            class="w-11 h-11 rounded-lg border border-[var(--border)] shrink-0"
            style="background: {currentHex};"
            title={currentHex}
          ></div>
          <div class="min-w-0">
            <label class="block text-[10px] uppercase tracking-wider text-[var(--muted)] mb-1" for="accent-hex">
              Hex
            </label>
            <input
              id="accent-hex"
              type="text"
              bind:value={hexInput}
              oninput={handleHexInput}
              onblur={resetHexInput}
              onkeydown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  resetHexInput();
                }
              }}
              maxlength="7"
              spellcheck="false"
              autocomplete="off"
              aria-invalid={Boolean(hexError)}
              class="w-full rounded-lg border bg-[var(--bg)] px-2.5 py-1.5 text-xs font-mono text-[var(--text)] outline-none transition {hexError
                ? 'border-red-400/60 focus:border-red-400'
                : 'border-[var(--border)] focus:border-[var(--accent)]'}"
            />
            {#if hexError}
              <div class="text-[10px] text-red-400 mt-1">{hexError}</div>
            {:else}
              <div class="text-[10px] text-[var(--muted)] mt-1">
                RGB {hexToRgb(currentHex).join(", ")}
              </div>
            {/if}
          </div>
        </div>
      </div>

      <div class="flex items-center justify-end gap-2 px-4 py-3 border-t border-[var(--border)]">
        <button
          type="button"
          onclick={onCancel}
          class="px-3 py-1.5 rounded-lg text-xs text-[var(--muted)] hover:text-[var(--text)] hover:bg-[var(--panel-hover)] transition"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={() => void apply()}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 transition"
        >
          <Check size={13} />
          Apply color
        </button>
      </div>
    </div>
  </div>
{/if}
