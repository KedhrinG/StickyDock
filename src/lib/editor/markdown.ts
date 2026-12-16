import { extractShaFromMediaUrl, mediaUrl } from "./mediaPipeline";

export interface TipTapNode {
  type: string;
  attrs?: Record<string, unknown>;
  marks?: Array<{ type: string; attrs?: Record<string, unknown> }>;
  text?: string;
  content?: TipTapNode[];
}

export function safeParseTipTapDoc(jsonStr: string | null | undefined, fallbackPlain = ""): TipTapNode {
  if (jsonStr && jsonStr.trim().startsWith("{")) {
    try {
      const parsed = JSON.parse(jsonStr) as TipTapNode;
      if (parsed && parsed.type === "doc") {
        return parsed;
      }
    } catch {
      // fall through
    }
  }
  return markdownToTiptapDoc(fallbackPlain);
}

export function extractPlainText(doc: TipTapNode): string {
  const lines: string[] = [];

  const collectInline = (nodes?: TipTapNode[]): string => {
    if (!nodes) return "";
    return nodes
      .map((n) => {
        if (n.type === "text") return n.text ?? "";
        if (n.type === "hardBreak") return "\n";
        if (n.content) return collectInline(n.content);
        return "";
      })
      .join("");
  };

  const walk = (node: TipTapNode) => {
    switch (node.type) {
      case "paragraph":
      case "heading":
        lines.push(collectInline(node.content));
        break;
      case "codeBlock":
        lines.push(collectInline(node.content));
        break;
      case "taskItem": {
        const checked = Boolean(node.attrs?.checked);
        const text = (node.content ?? []).map((c) => collectInline(c.content)).join(" ");
        lines.push(`${checked ? "[x]" : "[ ]"} ${text}`.trim());
        break;
      }
      case "listItem": {
        const text = (node.content ?? []).map((c) => collectInline(c.content)).join(" ");
        if (text) lines.push(text);
        break;
      }
      default:
        if (node.content) {
          for (const child of node.content) walk(child);
        }
        break;
    }
  };

  walk(doc);
  return lines.join("\n").trimEnd();
}

export function extractMediaHashes(doc: TipTapNode): string[] {
  const hashes = new Set<string>();
  const walk = (node: TipTapNode) => {
    if (node.type === "image") {
      const sha = extractShaFromMediaUrl(String(node.attrs?.src ?? ""));
      if (sha) hashes.add(sha);
    } else if (node.type === "stickyVideo") {
      const sha = String(node.attrs?.sha256 ?? "").toLowerCase();
      const poster = String(node.attrs?.posterSha256 ?? "").toLowerCase();
      if (/^[0-9a-f]{64}$/.test(sha)) hashes.add(sha);
      if (/^[0-9a-f]{64}$/.test(poster)) hashes.add(poster);
    }
    if (node.content) {
      for (const child of node.content) walk(child);
    }
  };
  walk(doc);
  return Array.from(hashes);
}

function serializeInline(nodes?: TipTapNode[]): string {
  if (!nodes) return "";
  return nodes
    .map((node) => {
      if (node.type === "hardBreak") return "  \n";
      if (node.type === "image") {
        const src = String(node.attrs?.src ?? "");
        const sha = extractShaFromMediaUrl(src);
        const alt = String(node.attrs?.alt ?? "image");
        return `![${alt}](${sha ? `sdmedia:${sha}` : src})`;
      }
      if (node.type !== "text") {
        return node.content ? serializeInline(node.content) : "";
      }

      let out = node.text ?? "";
      const marks = node.marks ?? [];
      for (const mark of marks) {
        if (mark.type === "code") out = `\`${out}\``;
        else if (mark.type === "bold") out = `**${out}**`;
        else if (mark.type === "italic") out = `*${out}*`;
        else if (mark.type === "strike") out = `~~${out}~~`;
        else if (mark.type === "underline") out = `<u>${out}</u>`;
        else if (mark.type === "highlight") {
          const color = mark.attrs?.color ? String(mark.attrs.color) : "";
          out = color ? `<mark data-color="${color}">${out}</mark>` : `==${out}==`;
        } else if (mark.type === "textStyle") {
          const styles: string[] = [];
          if (mark.attrs?.color) styles.push(`color:${String(mark.attrs.color)}`);
          if (mark.attrs?.fontFamily) styles.push(`font-family:${String(mark.attrs.fontFamily)}`);
          if (mark.attrs?.fontSize) styles.push(`font-size:${String(mark.attrs.fontSize)}`);
          if (styles.length > 0) {
            out = `<span style="${styles.join(";")}">${out}</span>`;
          }
        } else if (mark.type === "link" && mark.attrs?.href) {
          out = `[${out}](${String(mark.attrs.href)})`;
        }
      }
      return out;
    })
    .join("");
}

export function tiptapDocToMarkdown(doc: TipTapNode): string {
  const blocks: string[] = [];

  for (const node of doc.content ?? []) {
    switch (node.type) {
      case "heading": {
        const level = Math.min(6, Math.max(1, Number(node.attrs?.level ?? 1)));
        blocks.push(`${"#".repeat(level)} ${serializeInline(node.content)}`);
        break;
      }
      case "paragraph":
        blocks.push(serializeInline(node.content));
        break;
      case "blockquote": {
        const inner = (node.content ?? [])
          .map((c) => `> ${serializeInline(c.content)}`)
          .join("\n");
        blocks.push(inner);
        break;
      }
      case "codeBlock": {
        const lang = String(node.attrs?.language ?? "");
        const code = serializeInline(node.content);
        blocks.push(`\`\`\`${lang}\n${code}\n\`\`\``);
        break;
      }
      case "horizontalRule":
        blocks.push("---");
        break;
      case "bulletList": {
        const items = (node.content ?? []).map((item) => {
          const text = (item.content ?? []).map((c) => serializeInline(c.content)).join(" ");
          return `- ${text}`;
        });
        blocks.push(items.join("\n"));
        break;
      }
      case "orderedList": {
        const items = (node.content ?? []).map((item, idx) => {
          const text = (item.content ?? []).map((c) => serializeInline(c.content)).join(" ");
          return `${idx + 1}. ${text}`;
        });
        blocks.push(items.join("\n"));
        break;
      }
      case "taskList": {
        const items = (node.content ?? []).map((item) => {
          const checked = Boolean(item.attrs?.checked);
          const text = (item.content ?? []).map((c) => serializeInline(c.content)).join(" ");
          return `- [${checked ? "x" : " "}] ${text}`;
        });
        blocks.push(items.join("\n"));
        break;
      }
      case "image": {
        const src = String(node.attrs?.src ?? "");
        const sha = extractShaFromMediaUrl(src);
        const alt = String(node.attrs?.alt ?? "image");
        blocks.push(`![${alt}](${sha ? `sdmedia:${sha}` : src})`);
        break;
      }
      case "stickyVideo": {
        const sha = String(node.attrs?.sha256 ?? "");
        const poster = node.attrs?.posterSha256 ? String(node.attrs.posterSha256) : "";
        blocks.push(`![video|poster=${poster}](sdmedia:${sha})`);
        break;
      }
      default:
        blocks.push(serializeInline(node.content));
        break;
    }
  }

  return blocks.join("\n\n").trimEnd();
}

function parseStyleAttr(styleStr: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const part of styleStr.split(";")) {
    const idx = part.indexOf(":");
    if (idx === -1) continue;
    const key = part.slice(0, idx).trim().toLowerCase();
    const val = part.slice(idx + 1).trim();
    if (!val) continue;
    if (key === "color") out.color = val;
    else if (key === "font-family") out.fontFamily = val;
    else if (key === "font-size") out.fontSize = val;
  }
  return out;
}

function parseInlineMarkdown(
  text: string,
  inheritedMarks: Array<{ type: string; attrs?: Record<string, unknown> }> = [],
): TipTapNode[] {
  if (!text) return [];
  const nodes: TipTapNode[] = [];
  const tokenRe =
    /(<span\s+style="([^"]+)">([\s\S]*?)<\/span>|<mark\s+data-color="([^"]+)">([\s\S]*?)<\/mark>|\*\*[^*]+\*\*|~~[^~]+~~|==[^=]+==|<u>([\s\S]*?)<\/u>|`[^`]+`|\*[^*]+\*|\[[^\]]+\]\([^)]+\))/g;

  const pushText = (t: string, marks: Array<{ type: string; attrs?: Record<string, unknown> }>) => {
    if (!t) return;
    nodes.push(marks.length > 0 ? { type: "text", text: t, marks } : { type: "text", text: t });
  };

  let lastIdx = 0;
  for (const match of text.matchAll(tokenRe)) {
    const idx = match.index ?? 0;
    if (idx > lastIdx) {
      pushText(text.slice(lastIdx, idx), inheritedMarks);
    }
    const tok = match[0];
    if (match[1] && match[2] !== undefined) {
      const attrs = parseStyleAttr(match[2]);
      const nextMarks = Object.keys(attrs).length
        ? [...inheritedMarks, { type: "textStyle", attrs }]
        : inheritedMarks;
      nodes.push(...parseInlineMarkdown(match[3] ?? "", nextMarks));
    } else if (match[4] !== undefined) {
      const nextMarks = [
        ...inheritedMarks,
        { type: "highlight", attrs: { color: match[4] } },
      ];
      nodes.push(...parseInlineMarkdown(match[5] ?? "", nextMarks));
    } else if (match[6] !== undefined) {
      nodes.push(...parseInlineMarkdown(match[6], [...inheritedMarks, { type: "underline" }]));
    } else if (tok.startsWith("**") && tok.endsWith("**")) {
      nodes.push(...parseInlineMarkdown(tok.slice(2, -2), [...inheritedMarks, { type: "bold" }]));
    } else if (tok.startsWith("~~") && tok.endsWith("~~")) {
      nodes.push(...parseInlineMarkdown(tok.slice(2, -2), [...inheritedMarks, { type: "strike" }]));
    } else if (tok.startsWith("==") && tok.endsWith("==")) {
      nodes.push(...parseInlineMarkdown(tok.slice(2, -2), [...inheritedMarks, { type: "highlight" }]));
    } else if (tok.startsWith("`") && tok.endsWith("`")) {
      pushText(tok.slice(1, -1), [...inheritedMarks, { type: "code" }]);
    } else if (tok.startsWith("*") && tok.endsWith("*")) {
      nodes.push(...parseInlineMarkdown(tok.slice(1, -1), [...inheritedMarks, { type: "italic" }]));
    } else if (tok.startsWith("[")) {
      const m = tok.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      if (m) {
        pushText(m[1], [...inheritedMarks, { type: "link", attrs: { href: m[2] } }]);
      }
    }
    lastIdx = idx + tok.length;
  }

  if (lastIdx < text.length) {
    pushText(text.slice(lastIdx), inheritedMarks);
  }
  return nodes;
}

export function markdownToTiptapDoc(md: string): TipTapNode {
  const lines = md.replace(/\r\n/g, "\n").split("\n");
  const content: TipTapNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Fenced code block
    if (line.trimStart().startsWith("```")) {
      const lang = line.trim().slice(3).trim();
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trimStart().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      i++; // skip closing ```
      content.push({
        type: "codeBlock",
        attrs: lang ? { language: lang } : {},
        content: codeLines.length ? [{ type: "text", text: codeLines.join("\n") }] : [],
      });
      continue;
    }

    // Horizontal rule
    if (/^---+$/.test(line.trim())) {
      content.push({ type: "horizontalRule" });
      i++;
      continue;
    }

    // Video embed ![video|poster=...](sdmedia:...)
    const vidMatch = line.trim().match(/^!\[video(?:\|poster=([0-9a-fA-F]*))?\]\(sdmedia:([0-9a-fA-F]{64})\)$/);
    if (vidMatch) {
      content.push({
        type: "stickyVideo",
        attrs: {
          sha256: vidMatch[2].toLowerCase(),
          posterSha256: vidMatch[1] ? vidMatch[1].toLowerCase() : null,
          mimeType: "video/mp4",
          title: "Video",
        },
      });
      i++;
      continue;
    }

    // Image embed ![alt](sdmedia:... | url)
    const imgMatch = line.trim().match(/^!\[([^\]]*)\]\(([^)]+)\)$/);
    if (imgMatch) {
      const rawUrl = imgMatch[2];
      const sha = extractShaFromMediaUrl(rawUrl);
      content.push({
        type: "image",
        attrs: {
          src: sha ? mediaUrl(sha) : rawUrl,
          alt: imgMatch[1] || "image",
        },
      });
      i++;
      continue;
    }

    // Headings
    const hMatch = line.match(/^(#{1,6})\s+(.*)$/);
    if (hMatch) {
      content.push({
        type: "heading",
        attrs: { level: hMatch[1].length },
        content: parseInlineMarkdown(hMatch[2]),
      });
      i++;
      continue;
    }

    // Task list
    if (/^\s*-\s+\[( |x|X)\]\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length) {
        const tm = lines[i].match(/^\s*-\s+\[( |x|X)\]\s+(.*)$/);
        if (!tm) break;
        items.push({
          type: "taskItem",
          attrs: { checked: tm[1].toLowerCase() === "x" },
          content: [{ type: "paragraph", content: parseInlineMarkdown(tm[2]) }],
        });
        i++;
      }
      content.push({ type: "taskList", content: items });
      continue;
    }

    // Bullet list
    if (/^\s*[-*]\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length) {
        const bm = lines[i].match(/^\s*[-*]\s+(.*)$/);
        if (!bm || /^\s*-\s+\[( |x|X)\]\s+/.test(lines[i])) break;
        items.push({
          type: "listItem",
          content: [{ type: "paragraph", content: parseInlineMarkdown(bm[1]) }],
        });
        i++;
      }
      content.push({ type: "bulletList", content: items });
      continue;
    }

    // Ordered list
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: TipTapNode[] = [];
      while (i < lines.length) {
        const om = lines[i].match(/^\s*\d+\.\s+(.*)$/);
        if (!om) break;
        items.push({
          type: "listItem",
          content: [{ type: "paragraph", content: parseInlineMarkdown(om[1]) }],
        });
        i++;
      }
      content.push({ type: "orderedList", content: items });
      continue;
    }

    // Blockquote
    if (line.startsWith("> ")) {
      const qLines: TipTapNode[] = [];
      while (i < lines.length && lines[i].startsWith("> ")) {
        qLines.push({
          type: "paragraph",
          content: parseInlineMarkdown(lines[i].slice(2)),
        });
        i++;
      }
      content.push({ type: "blockquote", content: qLines });
      continue;
    }

    // Empty line separator
    if (line.trim() === "") {
      if (content.length === 0) {
        content.push({ type: "paragraph" });
      }
      i++;
      continue;
    }

    // Standard paragraph
    const inline = parseInlineMarkdown(line);
    content.push({
      type: "paragraph",
      content: inline.length ? inline : undefined,
    });
    i++;
  }

  return {
    type: "doc",
    content: content.length ? content : [{ type: "paragraph" }],
  };
}

function escapeHtml(s: string): string {
  return s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function renderInlineHtml(nodes?: TipTapNode[]): string {
  if (!nodes) return "";
  return nodes
    .map((node) => {
      if (node.type === "hardBreak") return "<br />";
      if (node.type === "image") {
        const src = String(node.attrs?.src ?? "");
        const sha = extractShaFromMediaUrl(src);
        const safeSrc = sha ? mediaUrl(sha) : "";
        return safeSrc
          ? `<img src="${escapeHtml(safeSrc)}" alt="image" class="mt-1 max-h-24 rounded-md object-cover" />`
          : "";
      }
      if (node.type !== "text") {
        return node.content ? renderInlineHtml(node.content) : "";
      }
      let out = escapeHtml(node.text ?? "");
      for (const mark of node.marks ?? []) {
        if (mark.type === "bold") out = `<strong>${out}</strong>`;
        else if (mark.type === "italic") out = `<em>${out}</em>`;
        else if (mark.type === "underline") out = `<u>${out}</u>`;
        else if (mark.type === "strike") out = `<s>${out}</s>`;
        else if (mark.type === "code") out = `<code>${out}</code>`;
        else if (mark.type === "highlight") {
          const bg = mark.attrs?.color ? escapeHtml(String(mark.attrs.color)) : "#FEF08A";
          out = `<mark style="background-color:${bg};color:#0f172a;">${out}</mark>`;
        } else if (mark.type === "textStyle") {
          const st: string[] = [];
          if (mark.attrs?.color) st.push(`color:${escapeHtml(String(mark.attrs.color))}`);
          if (mark.attrs?.fontFamily) {
            st.push(`font-family:${escapeHtml(String(mark.attrs.fontFamily))}`);
          }
          if (mark.attrs?.fontSize) st.push(`font-size:${escapeHtml(String(mark.attrs.fontSize))}`);
          if (st.length) out = `<span style="${st.join(";")}">${out}</span>`;
        }
      }
      return out;
    })
    .join("");
}

/**
 * Renders strictly escaped, sanitized HTML for Dock Mode rich note cards.
 */
export function tiptapDocToSafePreviewHtml(
  contentJson: string | null | undefined,
  fallbackPlain: string,
): string {
  const doc = safeParseTipTapDoc(contentJson, fallbackPlain);
  const parts: string[] = [];

  for (const node of (doc.content ?? []).slice(0, 8)) {
    switch (node.type) {
      case "heading": {
        const lvl = Math.min(3, Math.max(1, Number(node.attrs?.level ?? 2)));
        const tag = `h${lvl}`;
        parts.push(`<${tag}>${renderInlineHtml(node.content) || "&nbsp;"}</${tag}>`);
        break;
      }
      case "paragraph":
        parts.push(`<p>${renderInlineHtml(node.content) || "&nbsp;"}</p>`);
        break;
      case "bulletList": {
        const items = (node.content ?? [])
          .slice(0, 6)
          .map((it) => `<li>${renderInlineHtml(it.content)}</li>`)
          .join("");
        parts.push(`<ul>${items}</ul>`);
        break;
      }
      case "orderedList": {
        const items = (node.content ?? [])
          .slice(0, 6)
          .map((it) => `<li>${renderInlineHtml(it.content)}</li>`)
          .join("");
        parts.push(`<ol>${items}</ol>`);
        break;
      }
      case "taskList": {
        const items = (node.content ?? [])
          .slice(0, 6)
          .map((it) => {
            const box = it.attrs?.checked ? "☑" : "☐";
            return `<div class="flex items-start gap-1"><span>${box}</span><span>${renderInlineHtml(it.content)}</span></div>`;
          })
          .join("");
        parts.push(`<div>${items}</div>`);
        break;
      }
      case "codeBlock": {
        const txt = escapeHtml((node.content ?? []).map((n) => n.text ?? "").join(""));
        parts.push(`<pre class="rounded bg-black/20 p-1.5 font-mono text-[11px] overflow-hidden">${txt}</pre>`);
        break;
      }
      case "image": {
        const sha = extractShaFromMediaUrl(String(node.attrs?.src ?? ""));
        if (sha) {
          parts.push(`<img src="${escapeHtml(mediaUrl(sha))}" alt="image" class="my-1 max-h-24 rounded-md object-cover" />`);
        }
        break;
      }
      case "stickyVideo": {
        parts.push(`<div class="my-1 text-[11px] opacity-80">🎬 Embedded video</div>`);
        break;
      }
      default:
        parts.push(`<p>${renderInlineHtml(node.content)}</p>`);
        break;
    }
  }

  return parts.join("");
}
