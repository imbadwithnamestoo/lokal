<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  let {
    playing = true,
    bands = 48,
    class: className = "",
    color = null,
  }: {
    playing?: boolean;
    bands?: number;
    class?: string;
    color?: string | null;
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let accent = $state("#7c5cff");

  $effect(() => {
    if (color && /^#[0-9a-f]{6}$/i.test(color)) {
      accent = color;
    }
  });

  const MAX_BANDS = 96;
  const targets = new Float32Array(MAX_BANDS);
  const levels = new Float32Array(MAX_BANDS);
  const peaks = new Float32Array(MAX_BANDS);
  const peakHold = new Float32Array(MAX_BANDS);

  let cssW = 0;
  let cssH = 0;
  let dpr = 1;
  let raf = 0;
  let disposed = false;

  function clamp01(v: number) {
    return Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0;
  }

  function parseHex(hex: string): [number, number, number] {
    const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
    if (!m) return [124, 92, 255];
    return [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)];
  }

  function refreshAccent() {
    const raw = getComputedStyle(document.documentElement)
      .getPropertyValue("--accent")
      .trim();
    if (/^#[0-9a-f]{6}$/i.test(raw)) accent = raw;
  }

  function roundedTopRect(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    w: number,
    h: number,
    r: number
  ) {
    const radius = Math.min(r, w / 2, h);
    ctx.beginPath();
    ctx.moveTo(x, y + h);
    ctx.lineTo(x, y + radius);
    ctx.quadraticCurveTo(x, y, x + radius, y);
    ctx.lineTo(x + w - radius, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + radius);
    ctx.lineTo(x + w, y + h);
    ctx.closePath();
  }

  function draw() {
    raf = requestAnimationFrame(draw);
    if (!canvas || disposed) return;
    const ctx = canvas.getContext("2d");
    if (!ctx || cssW <= 0 || cssH <= 0) return;

    const [r, g, b] = parseHex(accent);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssW, cssH);

    const bandCount = Math.min(bands, MAX_BANDS);
    const slot = cssW / bandCount;
    const barW = Math.max(1.5, slot * 0.68);
    const offset = (slot - barW) / 2;
    const usable = cssH - 2;

    const grad = ctx.createLinearGradient(0, cssH, 0, 0);
    grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.22)`);
    grad.addColorStop(0.55, `rgba(${r}, ${g}, ${b}, 0.72)`);
    grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 1)`);

    for (let i = 0; i < bandCount; i++) {
      const target = targets[i];
      const cur = levels[i];
      const rate = target > cur ? 0.5 : 0.09;
      const next = cur + (target - cur) * rate;
      levels[i] = next < 0.001 ? 0 : next;

      if (next >= peaks[i]) {
        peaks[i] = next;
        peakHold[i] = 12;
      } else {
        if (peakHold[i] > 0) {
          peakHold[i] -= 1;
        } else {
          peaks[i] = Math.max(next, peaks[i] - 0.012);
        }
      }

      const h = Math.max(2, Math.pow(levels[i], 1.15) * usable);
      const x = i * slot + offset;
      const y = cssH - h;

      if (levels[i] > 0.001) {
        roundedTopRect(ctx, x, y, barW, h, barW / 2);
        ctx.fillStyle = grad;
        ctx.fill();

        ctx.fillStyle = `rgba(255, 255, 255, ${0.25 + levels[i] * 0.45})`;
        ctx.beginPath();
        ctx.arc(x + barW / 2, y + 1.5, Math.min(1.4, barW / 2.4), 0, Math.PI * 2);
        ctx.fill();
      } else {
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.18)`;
        ctx.beginPath();
        ctx.arc(x + barW / 2, cssH - 2, Math.min(1.2, barW / 2.4), 0, Math.PI * 2);
        ctx.fill();
      }

      if (peaks[i] > 0.02 && peaks[i] > levels[i] + 0.02) {
        const py = cssH - Math.max(2, Math.pow(peaks[i], 1.15) * usable);
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.55)`;
        ctx.fillRect(x, Math.max(0, py - 1), barW, 1.5);
      }
    }
  }

  onMount(() => {
    if (!color) refreshAccent();
    const mo = new MutationObserver(() => {
      if (!color) refreshAccent();
    });
    mo.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["style", "data-theme", "class"],
    });

    let ro: ResizeObserver | undefined;
    if (canvas) {
      ro = new ResizeObserver(() => {
        if (!canvas) return;
        const rect = canvas.getBoundingClientRect();
        cssW = rect.width;
        cssH = rect.height;
        dpr = Math.min(window.devicePixelRatio || 1, 2);
        canvas.width = Math.max(1, Math.round(cssW * dpr));
        canvas.height = Math.max(1, Math.round(cssH * dpr));
      });
      ro.observe(canvas);
    }
    raf = requestAnimationFrame(draw);

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      mo.disconnect();
      ro?.disconnect();
    };
  });

  $effect(() => {
    const isPlaying = playing;
    if (!isPlaying) {
      targets.fill(0);
      return;
    }
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      if (cancelled) return;
      try {
        const data = await invoke<number[]>("get_spectrum", { bands });
        if (!cancelled && Array.isArray(data)) {
          const n = Math.min(data.length, bands, MAX_BANDS);
          for (let i = 0; i < MAX_BANDS; i++) {
            targets[i] = i < n ? clamp01(data[i]) : 0;
          }
        }
      } catch {
      }
      if (!cancelled) timer = window.setTimeout(tick, 33);
    };
    void tick();
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
      targets.fill(0);
    };
  });
</script>

<canvas
  bind:this={canvas}
  class="block {className}"
  aria-hidden="true"
></canvas>
