import { invoke } from "@tauri-apps/api/core";

export type CoverPalette = [string, string, string];

type RGB = { r: number; g: number; b: number };

interface Bucket {
  r: number;
  g: number;
  b: number;
  weight: number;
}

const cache = new Map<string, Promise<CoverPalette | null>>();

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [h / 6, s, l];
}

function hueToChannel(p: number, q: number, t: number): number {
  let tt = t;
  if (tt < 0) tt += 1;
  if (tt > 1) tt -= 1;
  if (tt < 1 / 6) return p + (q - p) * 6 * tt;
  if (tt < 1 / 2) return q;
  if (tt < 2 / 3) return p + (q - p) * (2 / 3 - tt) * 6;
  return p;
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  if (s === 0) {
    const v = Math.round(l * 255);
    return [v, v, v];
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  return [
    Math.round(hueToChannel(p, q, h + 1 / 3) * 255),
    Math.round(hueToChannel(p, q, h) * 255),
    Math.round(hueToChannel(p, q, h - 1 / 3) * 255),
  ];
}

function toHex(r: number, g: number, b: number): string {
  const clamp = (v: number) => Math.min(255, Math.max(0, Math.round(v)));
  return `#${[r, g, b]
    .map((v) => clamp(v).toString(16).padStart(2, "0"))
    .join("")}`;
}

function colorDistance(a: RGB, b: RGB): number {
  const dr = a.r - b.r;
  const dg = a.g - b.g;
  const db = a.b - b.b;
  return Math.sqrt(dr * dr + dg * dg + db * db);
}

/** Clamp a sampled cover color into a range that reads well as a glow blob. */
function normalizeForAura(color: RGB): RGB {
  const [h, s, l] = rgbToHsl(color.r, color.g, color.b);
  const nl = Math.min(0.62, Math.max(0.36, l));
  const ns = s > 0.04 ? Math.min(1, s * 1.1) : s;
  const [r, g, b] = hslToRgb(h, ns, nl);
  return { r, g, b };
}

function extractPaletteFromPixels(data: Uint8ClampedArray): CoverPalette | null {
  const buckets = new Map<number, Bucket>();
  for (let i = 0; i < data.length; i += 4) {
    const a = data[i + 3];
    if (a < 128) continue;
    const r = data[i];
    const g = data[i + 1];
    const b = data[i + 2];
    const [, s, l] = rgbToHsl(r, g, b);
    // Favor colorful mid-tones over large flat black/white backgrounds.
    const midpoint = 1 - Math.abs(l - 0.5) * 2;
    const weight = 0.35 + s * 1.4 + midpoint * 0.5;
    const key = ((r >> 4) << 8) | ((g >> 4) << 4) | (b >> 4);
    let bucket = buckets.get(key);
    if (!bucket) {
      bucket = { r: 0, g: 0, b: 0, weight: 0 };
      buckets.set(key, bucket);
    }
    bucket.r += r * weight;
    bucket.g += g * weight;
    bucket.b += b * weight;
    bucket.weight += weight;
  }
  if (buckets.size === 0) return null;

  const candidates = Array.from(buckets.values())
    .map((bucket) => ({
      r: bucket.r / bucket.weight,
      g: bucket.g / bucket.weight,
      b: bucket.b / bucket.weight,
      weight: bucket.weight,
    }))
    .sort((a, b) => b.weight - a.weight);

  const picked: Bucket[] = [];
  const used = new Set<Bucket>();
  for (const threshold of [80, 45, 20, 0]) {
    for (const candidate of candidates) {
      if (picked.length >= 3) break;
      if (used.has(candidate)) continue;
      if (picked.some((p) => colorDistance(p, candidate) < threshold)) continue;
      used.add(candidate);
      picked.push(candidate);
    }
    if (picked.length >= 3) break;
  }
  if (picked.length === 0) return null;
  while (picked.length < 3) {
    const base = picked[picked.length % picked.length];
    const shift = picked.length === 1 ? -18 : 18;
    picked.push({
      r: Math.min(255, Math.max(0, base.r + shift)),
      g: base.g,
      b: Math.min(255, Math.max(0, base.b - shift)),
      weight: base.weight,
    });
  }

  return picked.slice(0, 3).map((color) => {
    const aura = normalizeForAura(color);
    return toHex(aura.r, aura.g, aura.b);
  }) as CoverPalette;
}

async function loadImage(dataUrl: string): Promise<HTMLImageElement> {
  const img = new Image();
  img.decoding = "async";
  img.src = dataUrl;
  if (img.decode) {
    try {
      await img.decode();
      return img;
    } catch {}
  }
  if (img.complete) return img;
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error("Could not load cover image"));
  });
  return img;
}

async function extract(coverPath: string): Promise<CoverPalette | null> {
  try {
    const dataUrl = await invoke<string>("read_image_file", { path: coverPath });
    const img = await loadImage(dataUrl);
    const size = 32;
    const canvas = document.createElement("canvas");
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(img, 0, 0, size, size);
    const imageData = ctx.getImageData(0, 0, size, size);
    return extractPaletteFromPixels(imageData.data);
  } catch {
    return null;
  }
}

/** Returns three cover-derived colors, cached per cover path. */
export function getCoverPalette(coverPath: string): Promise<CoverPalette | null> {
  let pending = cache.get(coverPath);
  if (!pending) {
    pending = extract(coverPath);
    cache.set(coverPath, pending);
  }
  return pending;
}
