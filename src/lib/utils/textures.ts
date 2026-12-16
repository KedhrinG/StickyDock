import type { CustomTexture } from "../api/types";
import { mediaUrl } from "../editor/mediaPipeline";

export type TextureFitMode = "tile" | "contain" | "cover" | "stretch";

export interface TextureSpec {
  baseId: string;
  mode: TextureFitMode;
  scale: number; // percentage 25..250, used when mode === "tile"
  opacity: number; // percentage 5..100
}

export interface ProceduralTextureDef {
  id: string;
  name: string;
}

export const PROCEDURAL_TEXTURES: ProceduralTextureDef[] = [
  { id: "none", name: "Clean Solid" },
  { id: "paper_grain", name: "Paper Grain" },
  { id: "dot_grid", name: "Dot Grid" },
  { id: "ruled_lines", name: "Ruled Lines" },
  { id: "graph_paper", name: "Graph Paper" },
  { id: "carbon_weave", name: "Carbon Weave" },
  { id: "subtle_noise", name: "Subtle Noise" },
];

export function parseTextureSpec(textureId: string | null | undefined): TextureSpec {
  if (!textureId || textureId === "none") {
    return { baseId: "none", mode: "tile", scale: 100, opacity: 100 };
  }
  const qIdx = textureId.indexOf("?");
  if (qIdx === -1) {
    return { baseId: textureId, mode: "tile", scale: 100, opacity: 100 };
  }
  const baseId = textureId.slice(0, qIdx) || "none";
  const params = new URLSearchParams(textureId.slice(qIdx + 1));
  const rawMode = params.get("mode");
  const mode: TextureFitMode =
    rawMode === "contain" || rawMode === "cover" || rawMode === "stretch"
      ? rawMode
      : "tile";
  const parsedScale = Number(params.get("scale") ?? 100);
  const scale = Number.isFinite(parsedScale)
    ? Math.min(250, Math.max(25, Math.round(parsedScale)))
    : 100;
  const parsedOpacity = Number(params.get("opacity") ?? 100);
  const opacity = Number.isFinite(parsedOpacity)
    ? Math.min(100, Math.max(5, Math.round(parsedOpacity)))
    : 100;
  return { baseId, mode, scale, opacity };
}

export function buildTextureSpec(
  baseId: string,
  mode: TextureFitMode = "tile",
  scale = 100,
  opacity = 100,
): string {
  if (!baseId || baseId === "none") return "none";
  const clampedScale = Math.min(250, Math.max(25, Math.round(scale)));
  const clampedOpacity = Math.min(100, Math.max(5, Math.round(opacity)));
  if (mode === "tile" && clampedScale === 100 && clampedOpacity === 100) {
    return baseId;
  }
  const params = new URLSearchParams();
  if (mode !== "tile") params.set("mode", mode);
  if (clampedScale !== 100) params.set("scale", String(clampedScale));
  if (clampedOpacity !== 100) params.set("opacity", String(clampedOpacity));
  return `${baseId}?${params.toString()}`;
}

function svgUri(svg: string): string {
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}

function backgroundSizeAndRepeat(
  baseTileW: number,
  baseTileH: number,
  mode: TextureFitMode,
  scale: number,
  isCustomAuto = false,
): string {
  if (mode === "contain") {
    return "background-repeat: no-repeat; background-position: center; background-size: contain;";
  }
  if (mode === "cover") {
    return "background-repeat: no-repeat; background-position: center; background-size: cover;";
  }
  if (mode === "stretch") {
    return "background-repeat: no-repeat; background-position: center; background-size: 100% 100%;";
  }
  if (isCustomAuto) {
    if (scale === 100) {
      return "background-repeat: repeat; background-size: auto;";
    }
    return `background-repeat: repeat; background-size: ${Math.round(scale * 1.4)}px auto;`;
  }
  const w = Math.max(6, Math.round((baseTileW * scale) / 100));
  const h = Math.max(6, Math.round((baseTileH * scale) / 100));
  return `background-repeat: repeat; background-size: ${w}px ${h}px;`;
}

/**
 * Computes zero-overhead inline CSS background-image/size rules for procedural SVG/CSS
 * or user-imported tileable textures. Returns "" when disabled (Super Lightweight Mode).
 */
export function getTextureStyle(
  textureId: string | null | undefined,
  isDark: boolean,
  customTextures: CustomTexture[] = [],
  disabled = false,
): string {
  if (disabled || !textureId || textureId === "none") {
    return "";
  }

  const { baseId, mode, scale } = parseTextureSpec(textureId);
  if (baseId === "none") {
    return "";
  }

  const ink = isDark ? "rgba(255,255,255," : "rgba(15,23,42,";

  switch (baseId) {
    case "paper_grain": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80" viewBox="0 0 80 80"><g fill="${ink}0.065)"><circle cx="12" cy="14" r="0.8"/><circle cx="38" cy="22" r="0.6"/><circle cx="64" cy="9" r="0.7"/><circle cx="24" cy="48" r="0.8"/><circle cx="54" cy="42" r="0.6"/><circle cx="71" cy="63" r="0.8"/><circle cx="9" cy="69" r="0.7"/><circle cx="43" cy="73" r="0.6"/></g><path d="M0 40H80M40 0V80" stroke="${ink}0.025)" stroke-width="1"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(80, 80, mode, scale)}`;
    }
    case "dot_grid": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 18 18"><circle cx="9" cy="9" r="1.05" fill="${ink}0.17)"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(18, 18, mode, scale)}`;
    }
    case "ruled_lines": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><line x1="0" y1="23.5" x2="24" y2="23.5" stroke="${ink}0.12)" stroke-width="1"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(24, 24, mode, scale)}`;
    }
    case "graph_paper": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><defs><pattern id="sm" width="20" height="20" patternUnits="userSpaceOnUse"><path d="M20 0H0V20" fill="none" stroke="${ink}0.07)" stroke-width="1"/></pattern></defs><rect width="100" height="100" fill="url(#sm)"/><path d="M100 0H0V100" fill="none" stroke="${ink}0.14)" stroke-width="1"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(100, 100, mode, scale)}`;
    }
    case "carbon_weave": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 12 12"><rect x="0" y="0" width="6" height="6" fill="${ink}0.065)"/><rect x="6" y="6" width="6" height="6" fill="${ink}0.065)"/><path d="M0 6L6 0M6 12L12 6" stroke="${ink}0.05)" stroke-width="1"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(12, 12, mode, scale)}`;
    }
    case "subtle_noise": {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><filter id="n"><feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves="2" stitchTiles="stitch"/></filter><rect width="120" height="120" filter="url(#n)" opacity="0.09"/></svg>`;
      return `background-image: ${svgUri(svg)}; ${backgroundSizeAndRepeat(120, 120, mode, scale)}`;
    }
    default: {
      const cleanId = baseId.startsWith("custom:")
        ? baseId.slice("custom:".length)
        : baseId;
      const custom = customTextures.find((t) => t.id === cleanId);
      if (custom) {
        return `background-image: url("${mediaUrl(custom.sha256)}"); ${backgroundSizeAndRepeat(160, 160, mode, scale, true)}`;
      }
      return "";
    }
  }
}
