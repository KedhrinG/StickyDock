<script lang="ts">
  import { untrack } from "svelte";
  import {
    hexToRgb,
    hsvToRgb,
    normalizeHex,
    rgbToHex,
    rgbToHsv,
  } from "../utils/color";
  import { getContrastPalette } from "../utils/contrast";

  interface Props {
    value: string;
    isDarkSurface?: boolean;
    onChange: (hex: string) => void;
  }

  let { value, isDarkSurface = false, onChange }: Props = $props();

  const initialRgb = untrack(() => hexToRgb(value));
  const initialHsv = rgbToHsv(initialRgb.r, initialRgb.g, initialRgb.b);

  let hue = $state(initialHsv.h);
  let sat = $state(initialHsv.s);
  let val = $state(initialHsv.v);
  let hexInput = $state(untrack(() => normalizeHex(value) ?? "#FEF08A"));
  let svBoxEl = $state<HTMLDivElement | null>(null);
  let draggingSv = $state(false);

  $effect(() => {
    const norm = normalizeHex(value);
    if (norm && norm !== hexInput) {
      hexInput = norm;
      const rgb = hexToRgb(norm);
      const next = rgbToHsv(rgb.r, rgb.g, rgb.b);
      if (next.s > 0.5) hue = next.h;
      sat = next.s;
      val = next.v;
    }
  });

  const rgb = $derived(hsvToRgb(hue, sat, val));
  const currentHex = $derived(rgbToHex(rgb.r, rgb.g, rgb.b));
  const contrast = $derived(getContrastPalette(currentHex));

  const QUICK_SWATCHES = [
    "#FEF08A",
    "#BBF7D0",
    "#BAE6FD",
    "#FECDD3",
    "#DDD6FE",
    "#FED7AA",
    "#F8FAFC",
    "#1E293B",
  ];

  function commitHsv(h: number, s: number, v: number) {
    hue = h;
    sat = s;
    val = v;
    const nextRgb = hsvToRgb(h, s, v);
    const nextHex = rgbToHex(nextRgb.r, nextRgb.g, nextRgb.b);
    hexInput = nextHex;
    onChange(nextHex);
  }

  function updateSvFromPointer(clientX: number, clientY: number) {
    if (!svBoxEl) return;
    const rect = svBoxEl.getBoundingClientRect();
    const x = Math.max(0, Math.min(rect.width, clientX - rect.left));
    const y = Math.max(0, Math.min(rect.height, clientY - rect.top));
    const nextSat = (x / rect.width) * 100;
    const nextVal = 100 - (y / rect.height) * 100;
    commitHsv(hue, nextSat, nextVal);
  }

  function handleHexInput(raw: string) {
    hexInput = raw;
    const norm = normalizeHex(raw);
    if (norm) {
      const nextRgb = hexToRgb(norm);
      const nextHsv = rgbToHsv(nextRgb.r, nextRgb.g, nextRgb.b);
      if (nextHsv.s > 0.5) hue = nextHsv.h;
      sat = nextHsv.s;
      val = nextHsv.v;
      onChange(norm);
    }
  }

  function handleRgbChannel(channel: "r" | "g" | "b", rawNum: number) {
    const clamped = Math.max(0, Math.min(255, Number.isFinite(rawNum) ? rawNum : 0));
    const next = { ...rgb, [channel]: clamped };
    const nextHex = rgbToHex(next.r, next.g, next.b);
    const nextHsv = rgbToHsv(next.r, next.g, next.b);
    if (nextHsv.s > 0.5) hue = nextHsv.h;
    sat = nextHsv.s;
    val = nextHsv.v;
    hexInput = nextHex;
    onChange(nextHex);
  }
</script>

<div class="space-y-2.5 select-none">
  <!-- 2D Saturation / Value Box -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={svBoxEl}
    onpointerdown={(e) => {
      draggingSv = true;
      e.currentTarget.setPointerCapture(e.pointerId);
      updateSvFromPointer(e.clientX, e.clientY);
    }}
    onpointermove={(e) => {
      if (draggingSv) updateSvFromPointer(e.clientX, e.clientY);
    }}
    onpointerup={() => (draggingSv = false)}
    style="background-color: hsl({hue}, 100%, 50%);"
    class="relative h-28 w-full cursor-crosshair overflow-hidden rounded-lg border border-black/20"
  >
    <div
      class="absolute inset-0"
      style="background: linear-gradient(to right, #ffffff, transparent);"
    ></div>
    <div
      class="absolute inset-0"
      style="background: linear-gradient(to top, #000000, transparent);"
    ></div>
    <div
      style="left: {sat}%; top: {100 - val}%; background-color: {currentHex};"
      class="pointer-events-none absolute h-3.5 w-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow"
    ></div>
  </div>

  <!-- Hue Slider -->
  <input
    type="range"
    aria-label="Hue"
    min="0"
    max="360"
    step="1"
    value={hue}
    oninput={(e) => commitHsv(Number(e.currentTarget.value), sat, val)}
    style="background: linear-gradient(to right, #ff0000, #ffff00, #00ff00, #00ffff, #0000ff, #ff00ff, #ff0000);"
    class="h-2.5 w-full cursor-pointer appearance-none rounded-full"
  />

  <!-- HEX + RGB Inputs + WCAG Badge -->
  <div class="grid grid-cols-5 items-center gap-1 text-[10px]">
    <div class="col-span-2">
      <input
        type="text"
        aria-label="HEX Color"
        value={hexInput}
        oninput={(e) => handleHexInput(e.currentTarget.value)}
        class="w-full rounded border px-1.5 py-1 font-mono text-[11px] outline-none {isDarkSurface
          ? 'border-slate-700 bg-slate-800 text-slate-100'
          : 'border-slate-300 bg-slate-50 text-slate-900'}"
      />
    </div>
    <input
      type="number"
      aria-label="Red"
      min="0"
      max="255"
      value={rgb.r}
      oninput={(e) => handleRgbChannel("r", Number(e.currentTarget.value))}
      class="rounded border px-1 py-1 text-center font-mono text-[10px] outline-none {isDarkSurface
        ? 'border-slate-700 bg-slate-800 text-slate-100'
        : 'border-slate-300 bg-slate-50 text-slate-900'}"
    />
    <input
      type="number"
      aria-label="Green"
      min="0"
      max="255"
      value={rgb.g}
      oninput={(e) => handleRgbChannel("g", Number(e.currentTarget.value))}
      class="rounded border px-1 py-1 text-center font-mono text-[10px] outline-none {isDarkSurface
        ? 'border-slate-700 bg-slate-800 text-slate-100'
        : 'border-slate-300 bg-slate-50 text-slate-900'}"
    />
    <input
      type="number"
      aria-label="Blue"
      min="0"
      max="255"
      value={rgb.b}
      oninput={(e) => handleRgbChannel("b", Number(e.currentTarget.value))}
      class="rounded border px-1 py-1 text-center font-mono text-[10px] outline-none {isDarkSurface
        ? 'border-slate-700 bg-slate-800 text-slate-100'
        : 'border-slate-300 bg-slate-50 text-slate-900'}"
    />
  </div>

  <!-- Swatches + Live WCAG Auto-Contrast Pill -->
  <div class="flex items-center justify-between gap-1.5">
    <div class="flex items-center gap-1">
      {#each QUICK_SWATCHES as hex (hex)}
        <button
          type="button"
          title={hex}
          onclick={() => handleHexInput(hex)}
          class="h-4.5 w-4.5 rounded-full border transition hover:scale-110 {currentHex === hex
            ? 'ring-2 ring-amber-400'
            : 'border-black/20'}"
          style="background-color: {hex}"
        ></button>
      {/each}
    </div>

    <span
      title="WCAG 2.1 automatic contrast ratio"
      style="background-color: {currentHex}; color: {contrast.text}; border-color: {contrast.border};"
      class="rounded-md border px-1.5 py-0.5 font-mono text-[9px] font-bold"
    >
      {contrast.wcagGrade} {contrast.contrastRatio}:1
    </span>
  </div>
</div>
