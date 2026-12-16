import { hexToRgb } from "./color";

export interface ContrastPalette {
  isDark: boolean;
  text: string;
  mutedText: string;
  border: string;
  headerBg: string;
  chipBg: string;
  hoverBg: string;
  caretColor: string;
  contrastRatio: number;
  wcagGrade: "AAA" | "AA";
}

function relativeLuminance(r: number, g: number, b: number): number {
  const channel = (v: number) => {
    const srgb = v / 255;
    return srgb <= 0.03928 ? srgb / 12.92 : Math.pow((srgb + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function contrastRatio(lumA: number, lumB: number): number {
  const lighter = Math.max(lumA, lumB);
  const darker = Math.min(lumA, lumB);
  return (lighter + 0.05) / (darker + 0.05);
}

/**
 * Computes WCAG 2.1 luminance-aware foreground & chrome colors for any background HEX.
 */
export function getContrastPalette(hex: string): ContrastPalette {
  const { r, g, b } = hexToRgb(hex);
  const bgLum = relativeLuminance(r, g, b);
  const darkTextLum = relativeLuminance(15, 23, 42); // #0F172A
  const lightTextLum = relativeLuminance(248, 250, 252); // #F8FAFC

  const darkRatio = contrastRatio(bgLum, darkTextLum);
  const lightRatio = contrastRatio(bgLum, lightTextLum);
  const isDark = lightRatio > darkRatio;
  const ratio = Number((isDark ? lightRatio : darkRatio).toFixed(1));
  const wcagGrade: "AAA" | "AA" = ratio >= 7.0 ? "AAA" : "AA";

  if (isDark) {
    return {
      isDark: true,
      text: "#F8FAFC",
      mutedText: "rgba(241, 245, 249, 0.72)",
      border: "rgba(255, 255, 255, 0.16)",
      headerBg: "rgba(0, 0, 0, 0.22)",
      chipBg: "rgba(255, 255, 255, 0.12)",
      hoverBg: "rgba(255, 255, 255, 0.14)",
      caretColor: "#FBBF24",
      contrastRatio: ratio,
      wcagGrade,
    };
  }

  return {
    isDark: false,
    text: "#0F172A",
    mutedText: "rgba(15, 23, 42, 0.65)",
    border: "rgba(15, 23, 42, 0.14)",
    headerBg: "rgba(15, 23, 42, 0.06)",
    chipBg: "rgba(15, 23, 42, 0.08)",
    hoverBg: "rgba(15, 23, 42, 0.09)",
    caretColor: "#0F172A",
    contrastRatio: ratio,
    wcagGrade,
  };
}
