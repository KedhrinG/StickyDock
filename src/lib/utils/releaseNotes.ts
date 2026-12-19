const LEGACY_BOILERPLATE_RE = /^Windows installers and auto-updater manifest\b/i;
const LEADING_MARKER_RE = /^([-*•]|\d+[.)]|#{1,6})\s+/;

export function parseReleaseNotes(raw: string | null | undefined): string[] {
  if (!raw) return [];
  const trimmed = raw.trim();
  if (!trimmed || LEGACY_BOILERPLATE_RE.test(trimmed)) return [];

  return trimmed
    .replace(/\\n/g, "\n")
    .split(/\r?\n/)
    .map((line) => line.trim().replace(LEADING_MARKER_RE, "").trim())
    .filter((line) => line.length > 0);
}

export function hasMeaningfulReleaseNotes(raw: string | null | undefined): boolean {
  return parseReleaseNotes(raw).length > 0;
}
