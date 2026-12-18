<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { Editor, Extension } from "@tiptap/core";
  import StarterKit from "@tiptap/starter-kit";
  import { TextStyle, Color, FontFamily } from "@tiptap/extension-text-style";
  import { Highlight } from "@tiptap/extension-highlight";
  import { TextAlign } from "@tiptap/extension-text-align";
  import { TaskList } from "@tiptap/extension-task-list";
  import { TaskItem } from "@tiptap/extension-task-item";
  import { Image } from "@tiptap/extension-image";
  import { Placeholder } from "@tiptap/extension-placeholder";
  import {
    AlignCenter,
    AlignLeft,
    AlignRight,
    Bold,
    CheckSquare,
    Code,
    FileCode2,
    Highlighter,
    ImagePlus,
    Italic,
    List,
    ListOrdered,
    Smile,
    SquareCode,
    Strikethrough,
    Underline as UnderlineIcon,
  } from "lucide-svelte";

  import { api } from "../api/tauri";
  import type { ContrastPalette } from "../utils/contrast";
  import { StickyVideoNode } from "../editor/stickyVideoNode";
  import {
    extractMediaHashes,
    extractPlainText,
    markdownToTiptapDoc,
    safeParseTipTapDoc,
    tiptapDocToMarkdown,
    type TipTapNode,
  } from "../editor/markdown";
  import {
    mediaUrl,
    processAndUploadImage,
    processAndUploadVideo,
  } from "../editor/mediaPipeline";
  import { searchEmojis, type NotoEmojiEntry } from "../emoji/notoData";
  import NotoEmojiPicker from "./NotoEmojiPicker.svelte";
  import EmojiAutocomplete from "./EmojiAutocomplete.svelte";

  interface EditorPayload {
    contentJson: string;
    contentMarkdown: string;
    plainText: string;
    mediaHashes: string[];
  }

  interface Props {
    noteId: string;
    contentJson: string;
    contentMarkdown: string;
    plainText: string;
    fontFamily: string;
    fontSize: number;
    compressImagesToWebp: boolean;
    webpQuality: number;
    palette: ContrastPalette;
    showToolbar?: boolean;
    onNativePickerActive?: (active: boolean) => void;
    onChange: (payload: EditorPayload) => void;
    onStyleChange: (patch: { fontFamily?: string; fontSize?: number }) => void;
  }

  let {
    noteId,
    contentJson,
    contentMarkdown,
    plainText,
    fontFamily,
    fontSize,
    compressImagesToWebp,
    webpQuality,
    palette,
    showToolbar = false,
    onNativePickerActive,
    onChange,
    onStyleChange,
  }: Props = $props();

  let editorEl = $state<HTMLDivElement | null>(null);
  let rawTextareaEl = $state<HTMLTextAreaElement | null>(null);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let editor = $state<Editor | null>(null);

  let rawMode = $state(false);
  let rawMarkdown = $state(untrack(() => contentMarkdown || plainText));
  let rawDirty = $state(false);
  let systemFonts = $state<string[]>([
    "system-ui",
    "Segoe UI",
    "Arial",
    "Georgia",
    "Consolas",
    "monospace",
  ]);
  let showEmojiPicker = $state(false);
  let showColorBar = $state(false);
  let uploadingMedia = $state(false);
  let uploadStatus = $state("");
  let uploadResultNotice = $state("");
  let uploadNoticeTimer: ReturnType<typeof setTimeout> | undefined;
  let savedColorSel: { from: number; to: number } | null = null;

  // Shortcode autocomplete state
  let acMatches = $state<NotoEmojiEntry[]>([]);
  let acIndex = $state(0);
  let acQueryLen = $state(0);
  let acTipTapRange = $state<{ from: number; to: number } | null>(null);
  let acRawRange = $state<{ start: number; end: number } | null>(null);

  // Clean up sub-popovers whenever the formatting toolbar collapses
  $effect(() => {
    if (!showToolbar) {
      showColorBar = false;
      showEmojiPicker = false;
    }
  });

  // Force reactive toolbar refresh on TipTap transactions
  let txTick = $state(0);

  const TEXT_COLORS = [
    "",
    "#0F172A",
    "#DC2626",
    "#EA580C",
    "#16A34A",
    "#2563EB",
    "#9333EA",
    "#F8FAFC",
  ];
  const HIGHLIGHT_COLORS = [
    "",
    "#FEF08A",
    "#BBF7D0",
    "#BAE6FD",
    "#FECDD3",
    "#DDD6FE",
    "#FED7AA",
  ];
  const FONT_SIZES = [11, 12, 13, 14, 15, 16, 18, 20, 24, 28];

  function emitFromDoc(doc: TipTapNode) {
    const jsonStr = JSON.stringify(doc);
    const md = tiptapDocToMarkdown(doc);
    const plain = extractPlainText(doc);
    const mediaHashes = extractMediaHashes(doc);
    rawMarkdown = md;
    onChange({
      contentJson: jsonStr,
      contentMarkdown: md,
      plainText: plain,
      mediaHashes,
    });
  }

  function updateTipTapAutocomplete(ed: Editor) {
    const { from, empty } = ed.state.selection;
    if (!empty) {
      acMatches = [];
      return;
    }
    const textBefore = ed.state.doc.textBetween(
      Math.max(0, from - 36),
      from,
      "\n",
      "\ufffc",
    );
    const m = textBefore.match(/(?:^|[\s(])(:[a-zA-Z0-9_+-]{2,})$/);
    if (!m) {
      acMatches = [];
      return;
    }
    const token = m[1];
    const results = searchEmojis(token.slice(1), 8);
    if (results.length === 0) {
      acMatches = [];
      return;
    }
    acMatches = results;
    acIndex = 0;
    acQueryLen = token.length;
    acTipTapRange = { from: from - token.length, to: from };
    acRawRange = null;
  }

  function updateRawAutocomplete(el: HTMLTextAreaElement) {
    const pos = el.selectionStart ?? 0;
    const before = el.value.slice(Math.max(0, pos - 36), pos);
    const m = before.match(/(?:^|[\s(])(:[a-zA-Z0-9_+-]{2,})$/);
    if (!m) {
      acMatches = [];
      return;
    }
    const token = m[1];
    const results = searchEmojis(token.slice(1), 8);
    if (results.length === 0) {
      acMatches = [];
      return;
    }
    acMatches = results;
    acIndex = 0;
    acQueryLen = token.length;
    acRawRange = { start: pos - token.length, end: pos };
    acTipTapRange = null;
  }

  function applyAutocomplete(entry: NotoEmojiEntry) {
    if (rawMode && rawTextareaEl && acRawRange) {
      const val = rawMarkdown;
      const next =
        val.slice(0, acRawRange.start) +
        entry.char +
        val.slice(acRawRange.end);
      const cursor = acRawRange.start + entry.char.length;
      rawMarkdown = next;
      acMatches = [];
      const doc = markdownToTiptapDoc(next);
      emitFromDoc(doc);
      requestAnimationFrame(() => {
        rawTextareaEl?.focus();
        rawTextareaEl?.setSelectionRange(cursor, cursor);
      });
      return;
    }

    if (editor && acTipTapRange) {
      editor
        .chain()
        .focus()
        .deleteRange(acTipTapRange)
        .insertContent(entry.char)
        .run();
      acMatches = [];
    }
  }

  function showTransientUploadNotice(msg: string) {
    uploadResultNotice = msg;
    if (uploadNoticeTimer) clearTimeout(uploadNoticeTimer);
    uploadNoticeTimer = setTimeout(() => {
      uploadResultNotice = "";
    }, 4500);
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  async function handleFiles(files: FileList | File[]) {
    const arr = Array.from(files);
    if (arr.length === 0) return;

    uploadingMedia = true;
    try {
      for (const file of arr) {
        if (file.type.startsWith("image/")) {
          uploadStatus = "Compressing image...";
          const result = await processAndUploadImage(
            file,
            noteId,
            compressImagesToWebp,
            webpQuality,
          );
          if (result.compressedToWebp && result.originalBytes > 0) {
            const pct = Math.max(
              0,
              Math.round((1 - result.compressedBytes / result.originalBytes) * 100),
            );
            showTransientUploadNotice(
              `WebP compressed: ${formatBytes(result.originalBytes)} → ${formatBytes(result.compressedBytes)} (-${pct}%)`,
            );
          } else {
            showTransientUploadNotice(
              `Image saved (${formatBytes(result.compressedBytes)})`,
            );
          }
          if (rawMode) {
            insertRawText(`![image](sdmedia:${result.asset.sha256})`);
          } else {
            editor
              ?.chain()
              .focus()
              .setImage({ src: mediaUrl(result.asset.sha256), alt: file.name || "image" })
              .run();
          }
        } else if (file.type.startsWith("video/")) {
          uploadStatus = "Generating video poster...";
          const asset = await processAndUploadVideo(file, noteId);
          if (rawMode) {
            insertRawText(
              `![video|poster=${asset.posterSha256 ?? ""}](sdmedia:${asset.sha256})`,
            );
          } else {
            editor
              ?.chain()
              .focus()
              .setStickyVideo({
                sha256: asset.sha256,
                posterSha256: asset.posterSha256,
                mimeType: asset.mimeType,
                title: file.name || "Video",
              })
              .run();
          }
        }
      }
    } finally {
      uploadingMedia = false;
      uploadStatus = "";
    }
  }

  function insertRawText(snippet: string) {
    if (!rawTextareaEl) return;
    const start = rawTextareaEl.selectionStart ?? rawMarkdown.length;
    const end = rawTextareaEl.selectionEnd ?? rawMarkdown.length;
    rawMarkdown =
      rawMarkdown.slice(0, start) + snippet + rawMarkdown.slice(end);
    rawDirty = true;
    const doc = markdownToTiptapDoc(rawMarkdown);
    emitFromDoc(doc);
  }

  function insertEmoji(char: string) {
    showEmojiPicker = false;
    if (rawMode) {
      insertRawText(char);
    } else {
      editor?.chain().focus().insertContent(char).run();
    }
  }

  function toggleRawMarkdown() {
    if (!rawMode) {
      if (editor) {
        rawMarkdown = tiptapDocToMarkdown(editor.getJSON() as TipTapNode);
      }
      rawDirty = false;
      rawMode = true;
    } else {
      if (rawDirty) {
        const doc = markdownToTiptapDoc(rawMarkdown);
        if (editor) {
          editor.commands.setContent(doc, { emitUpdate: false });
        }
        emitFromDoc(doc);
      }
      rawDirty = false;
      rawMode = false;
    }
    acMatches = [];
  }

  const FontSizeExtension = Extension.create({
    name: "stickyFontSize",
    addGlobalAttributes() {
      return [
        {
          types: ["textStyle"],
          attributes: {
            fontSize: {
              default: null,
              parseHTML: (element: HTMLElement) => element.style.fontSize || null,
              renderHTML: (attributes: Record<string, unknown>) => {
                if (!attributes.fontSize) return {};
                return { style: `font-size: ${String(attributes.fontSize)}` };
              },
            },
          },
        },
      ];
    },
  });

  const StickyListEnterExtension = Extension.create({
    name: "stickyListEnter",
    priority: 1000,
    addKeyboardShortcuts() {
      return {
        Enter: ({ editor: ed }) => {
          return ed.commands.command(({ state, tr, dispatch }) => {
            const fromPos = state.selection.$from;
            const empty = state.selection.empty;
            if (!empty || fromPos.parent.content.size !== 0 || fromPos.depth < 2) {
              return false;
            }
            const item = fromPos.node(fromPos.depth - 1);
            if (item.type.name !== "listItem" && item.type.name !== "taskItem") {
              return false;
            }
            if (dispatch) {
              const typesAfter =
                item.type.name === "taskItem"
                  ? [
                      { type: item.type, attrs: { checked: false } },
                      { type: fromPos.parent.type },
                    ]
                  : undefined;
              tr.split(fromPos.pos, 2, typesAfter);
              dispatch(tr.scrollIntoView());
            }
            return true;
          });
        },
      };
    },
  });

  onMount(() => {
    void api.listSystemFonts().then((fonts) => {
      if (fonts.length > 0) systemFonts = fonts;
    });

    if (!editorEl) return;
    const initialDoc = safeParseTipTapDoc(contentJson, contentMarkdown || plainText);

    const ed = new Editor({
      element: editorEl,
      extensions: [
        StarterKit.configure({
          heading: { levels: [1, 2, 3] },
          link: { openOnClick: false },
        }),
        TextStyle,
        Color,
        FontFamily,
        FontSizeExtension,
        StickyListEnterExtension,
        Highlight.configure({ multicolor: true }),
        TextAlign.configure({ types: ["heading", "paragraph"] }),
        TaskList,
        TaskItem.configure({ nested: true }),
        Image.configure({ inline: false, allowBase64: false }),
        StickyVideoNode,
        Placeholder.configure({ placeholder: "Write a sticky note..." }),
      ],
      content: initialDoc,
      editorProps: {
        handleKeyDown: (_view, event) => {
          if (acMatches.length > 0) {
            if (event.key === "ArrowDown") {
              event.preventDefault();
              acIndex = (acIndex + 1) % acMatches.length;
              return true;
            }
            if (event.key === "ArrowUp") {
              event.preventDefault();
              acIndex = (acIndex - 1 + acMatches.length) % acMatches.length;
              return true;
            }
            if (event.key === "Enter" || event.key === "Tab") {
              event.preventDefault();
              applyAutocomplete(acMatches[acIndex]);
              return true;
            }
            if (event.key === "Escape") {
              acMatches = [];
              return true;
            }
          }
          return false;
        },
        handlePaste: (_view, event) => {
          const mediaFiles: File[] = [];
          const rawFiles = event.clipboardData?.files;
          if (rawFiles && rawFiles.length > 0) {
            for (const f of Array.from(rawFiles)) {
              if (f.type.startsWith("image/") || f.type.startsWith("video/")) {
                mediaFiles.push(f);
              }
            }
          }
          if (mediaFiles.length === 0 && event.clipboardData?.items) {
            for (const item of Array.from(event.clipboardData.items)) {
              if (
                item.kind === "file" &&
                (item.type.startsWith("image/") || item.type.startsWith("video/"))
              ) {
                const f = item.getAsFile();
                if (f) mediaFiles.push(f);
              }
            }
          }
          if (mediaFiles.length > 0) {
            event.preventDefault();
            void handleFiles(mediaFiles);
            return true;
          }
          return false;
        },
        handleDrop: (_view, event) => {
          const files = event.dataTransfer?.files;
          if (files && files.length > 0) {
            const mediaFiles = Array.from(files).filter(
              (f) => f.type.startsWith("image/") || f.type.startsWith("video/"),
            );
            if (mediaFiles.length > 0) {
              event.preventDefault();
              void handleFiles(mediaFiles);
              return true;
            }
          }
          return false;
        },
      },
      onTransaction: () => {
        txTick++;
      },
      onUpdate: ({ editor: current }) => {
        updateTipTapAutocomplete(current);
        emitFromDoc(current.getJSON() as TipTapNode);
      },
    });

    editor = ed;
  });

  // Apply genuine external remote updates only when editor is NOT focused (prevents wiping active typing)
  $effect(() => {
    const incomingJson = contentJson;
    if (!editor || editor.isFocused || rawMode) return;
    try {
      const currentStr = JSON.stringify(editor.getJSON());
      if (currentStr !== incomingJson && incomingJson) {
        const parsed = safeParseTipTapDoc(incomingJson, contentMarkdown || plainText);
        editor.commands.setContent(parsed, { emitUpdate: false });
        rawMarkdown = tiptapDocToMarkdown(parsed);
      }
    } catch {
      // Ignore transient parse failures
    }
  });

  onDestroy(() => {
    if (uploadNoticeTimer) clearTimeout(uploadNoticeTimer);
    editor?.destroy();
    editor = null;
  });

  function isActive(name: string, attrs?: Record<string, unknown>): boolean {
    void txTick;
    return editor ? editor.isActive(name, attrs) : false;
  }

  const activeFontFamily = $derived.by(() => {
    void txTick;
    if (!rawMode && editor) {
      const ff = editor.getAttributes("textStyle").fontFamily as string | undefined;
      if (ff) return ff;
    }
    return fontFamily;
  });

  const activeFontSize = $derived.by(() => {
    void txTick;
    if (!rawMode && editor) {
      const fs = editor.getAttributes("textStyle").fontSize as string | undefined;
      if (fs) {
        const parsed = parseInt(fs, 10);
        if (!Number.isNaN(parsed)) return parsed;
      }
    }
    return fontSize;
  });

  const activeTextColor = $derived.by(() => {
    void txTick;
    if (!rawMode && editor) {
      return (editor.getAttributes("textStyle").color as string | undefined) || "#0f172a";
    }
    return "#0f172a";
  });

  function handleFontFamilyChange(nextFont: string) {
    if (!rawMode && editor) {
      editor.chain().focus().setFontFamily(nextFont).run();
      if (editor.state.doc.textContent.trim().length === 0) {
        onStyleChange({ fontFamily: nextFont });
      }
    } else {
      onStyleChange({ fontFamily: nextFont });
    }
  }

  function handleFontSizeChange(nextSize: number) {
    if (!rawMode && editor) {
      editor.chain().focus().setMark("textStyle", { fontSize: `${nextSize}px` }).run();
      if (editor.state.doc.textContent.trim().length === 0) {
        onStyleChange({ fontSize: nextSize });
      }
    } else {
      onStyleChange({ fontSize: nextSize });
    }
  }
</script>

<div class="relative flex min-h-0 flex-1 flex-col">
  {#if showToolbar}
    <!-- Compact Formatting Toolbar -->
    <div
      style="border-color: {palette.border}; background-color: {palette.headerBg};"
      class="flex flex-wrap items-center gap-0.5 border-b px-1.5 py-1 text-[11px]"
    >
    <!-- Font Family & Size (applies to selection/cursor or empty note base) -->
    <select
      aria-label="Font Family"
      title="Font family for selected text (or cursor)"
      value={activeFontFamily}
      onchange={(e) => handleFontFamilyChange(e.currentTarget.value)}
      style="color: {palette.text}; border-color: {palette.border};"
      class="max-w-[92px] truncate rounded border bg-transparent px-1 py-0.5 text-[10px] outline-none"
    >
      {#each systemFonts as font (font)}
        <option value={font} class="bg-slate-900 text-white">{font}</option>
      {/each}
    </select>

    <select
      aria-label="Font Size"
      title="Font size for selected text (or cursor)"
      value={activeFontSize}
      onchange={(e) => handleFontSizeChange(Number(e.currentTarget.value))}
      style="color: {palette.text}; border-color: {palette.border};"
      class="rounded border bg-transparent px-1 py-0.5 text-[10px] outline-none"
    >
      {#each FONT_SIZES as sz (sz)}
        <option value={sz} class="bg-slate-900 text-white">{sz}px</option>
      {/each}
    </select>

    <div class="mx-0.5 h-3.5 w-px bg-current opacity-20"></div>

    {#if !rawMode}
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleBold().run()}
        title="Bold (Ctrl+B)"
        class="rounded p-1 transition {isActive('bold') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Bold class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleItalic().run()}
        title="Italic (Ctrl+I)"
        class="rounded p-1 transition {isActive('italic') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Italic class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleUnderline().run()}
        title="Underline (Ctrl+U)"
        class="rounded p-1 transition {isActive('underline') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <UnderlineIcon class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleStrike().run()}
        title="Strikethrough"
        class="rounded p-1 transition {isActive('strike') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Strikethrough class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleCode().run()}
        title="Inline Code"
        class="rounded p-1 transition {isActive('code') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Code class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleCodeBlock().run()}
        title="Code Block"
        class="rounded p-1 transition {isActive('codeBlock') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <SquareCode class="h-3 w-3" />
      </button>

      <div class="mx-0.5 h-3.5 w-px bg-current opacity-20"></div>

      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleBulletList().run()}
        title="Bullet List"
        class="rounded p-1 transition {isActive('bulletList') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <List class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleOrderedList().run()}
        title="Ordered List"
        class="rounded p-1 transition {isActive('orderedList') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <ListOrdered class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().toggleTaskList().run()}
        title="Checklist"
        class="rounded p-1 transition {isActive('taskList') ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <CheckSquare class="h-3 w-3" />
      </button>

      <button
        type="button"
        onclick={() => editor?.chain().focus().setTextAlign("left").run()}
        title="Align Left"
        class="rounded p-1 transition {isActive('textAlign', { textAlign: 'left' }) ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <AlignLeft class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().setTextAlign("center").run()}
        title="Align Center"
        class="rounded p-1 transition {isActive('textAlign', { textAlign: 'center' }) ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <AlignCenter class="h-3 w-3" />
      </button>
      <button
        type="button"
        onclick={() => editor?.chain().focus().setTextAlign("right").run()}
        title="Align Right"
        class="rounded p-1 transition {isActive('textAlign', { textAlign: 'right' }) ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <AlignRight class="h-3 w-3" />
      </button>

      <button
        type="button"
        onclick={() => (showColorBar = !showColorBar)}
        title="Text & Highlight Colors"
        class="rounded p-1 transition {showColorBar ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Highlighter class="h-3 w-3" />
      </button>
    {/if}

    <div class="ml-auto flex items-center gap-0.5">
      <button
        type="button"
        onclick={() => {
          onNativePickerActive?.(true);
          fileInputEl?.click();
        }}
        title="Insert Image or Video"
        class="rounded p-1 transition hover:bg-current/10"
      >
        <ImagePlus class="h-3.5 w-3.5" />
      </button>

      <button
        type="button"
        onclick={() => (showEmojiPicker = !showEmojiPicker)}
        title="Google Noto Emoji Picker"
        class="rounded p-1 transition {showEmojiPicker ? 'bg-amber-400 text-slate-900' : 'hover:bg-current/10'}"
      >
        <Smile class="h-3.5 w-3.5" />
      </button>

      <button
        type="button"
        onclick={toggleRawMarkdown}
        title={rawMode ? "Switch to Rendered Rich View" : "Switch to Raw Markdown"}
        class="flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-semibold transition {rawMode
          ? 'bg-amber-400 text-slate-900'
          : 'hover:bg-current/10'}"
      >
        <FileCode2 class="h-3 w-3" />
        <span>{rawMode ? "MD" : "Rich"}</span>
      </button>
    </div>
    </div>
  {/if}

  <!-- Optional Text & Highlight Color Strip -->
  {#if showToolbar && showColorBar && !rawMode}
    <div
      style="border-color: {palette.border}; background-color: {palette.headerBg};"
      class="flex flex-wrap items-center gap-2 border-b px-2 py-1 text-[10px]"
    >
      <div class="flex items-center gap-1">
        <span class="opacity-70">Text:</span>
        {#each TEXT_COLORS as hex (hex || "reset")}
          <button
            type="button"
            title={hex || "Default text color"}
            onmousedown={(e) => e.preventDefault()}
            onclick={() => {
              if (!hex) editor?.chain().focus().unsetColor().run();
              else editor?.chain().focus().setColor(hex).run();
            }}
            class="h-3.5 w-3.5 rounded-full border border-black/25"
            style="background: {hex || 'linear-gradient(135deg,#fff 45%,#ef4444 45%,#ef4444 55%,#fff 55%)'}"
          ></button>
        {/each}
        <label
          title="Custom text color"
          onpointerdown={() => {
            onNativePickerActive?.(true);
            if (editor) {
              savedColorSel = {
                from: editor.state.selection.from,
                to: editor.state.selection.to,
              };
            }
          }}
          class="relative flex h-4 w-4 cursor-pointer items-center justify-center overflow-hidden rounded-full border border-black/30"
          style="background-color: {activeTextColor};"
        >
          <input
            type="color"
            value={activeTextColor}
            oninput={(e) => {
              if (!editor) return;
              const chain = editor.chain();
              if (savedColorSel) {
                chain.setTextSelection(savedColorSel);
              }
              chain.setColor(e.currentTarget.value).run();
            }}
            onchange={(e) => {
              onNativePickerActive?.(false);
              if (!editor) return;
              const chain = editor.chain().focus();
              if (savedColorSel) {
                chain.setTextSelection(savedColorSel);
              }
              chain.setColor(e.currentTarget.value).run();
              savedColorSel = null;
            }}
            onblur={() => onNativePickerActive?.(false)}
            class="absolute inset-0 cursor-pointer opacity-0"
          />
        </label>
      </div>
      <div class="flex items-center gap-1">
        <span class="opacity-70">Highlight:</span>
        {#each HIGHLIGHT_COLORS as hex (hex || "none")}
          <button
            type="button"
            title={hex || "Remove highlight"}
            onmousedown={(e) => e.preventDefault()}
            onclick={() => {
              if (!hex) editor?.chain().focus().unsetHighlight().run();
              else editor?.chain().focus().toggleHighlight({ color: hex }).run();
            }}
            class="h-3.5 w-3.5 rounded border border-black/25"
            style="background: {hex || 'linear-gradient(135deg,#fff 45%,#ef4444 45%,#ef4444 55%,#fff 55%)'}"
          ></button>
        {/each}
      </div>
    </div>
  {/if}

  {#if uploadingMedia}
    <div class="bg-amber-400/20 px-2.5 py-1 text-[10px] font-semibold">
      {uploadStatus || "Saving media..."}
    </div>
  {:else if uploadResultNotice}
    <div class="bg-emerald-500/15 px-2.5 py-1 text-[10px] font-semibold">
      {uploadResultNotice}
    </div>
  {/if}

  <!-- Hidden File Input -->
  <input
    bind:this={fileInputEl}
    type="file"
    accept="image/*,video/*"
    multiple
    class="hidden"
    onchange={(e) => {
      onNativePickerActive?.(false);
      const files = e.currentTarget.files;
      if (files) void handleFiles(files);
      e.currentTarget.value = "";
    }}
    oncancel={() => onNativePickerActive?.(false)}
  />

  <!-- Editor Surface -->
  <div class="relative min-h-0 flex-1 overflow-y-auto [contain:layout_paint]">
    {#if rawMode}
      <textarea
        bind:this={rawTextareaEl}
        value={rawMarkdown}
        oninput={(e) => {
          rawMarkdown = e.currentTarget.value;
          rawDirty = true;
          updateRawAutocomplete(e.currentTarget);
          const doc = markdownToTiptapDoc(rawMarkdown);
          emitFromDoc(doc);
        }}
        onkeydown={(e) => {
          if (acMatches.length > 0) {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              acIndex = (acIndex + 1) % acMatches.length;
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              acIndex = (acIndex - 1 + acMatches.length) % acMatches.length;
            } else if (e.key === "Enter" || e.key === "Tab") {
              e.preventDefault();
              applyAutocomplete(acMatches[acIndex]);
            } else if (e.key === "Escape") {
              acMatches = [];
            }
          }
        }}
        placeholder="Markdown source..."
        style="color: {palette.text}; caret-color: {palette.caretColor}; font-size: {fontSize}px;"
        class="h-full w-full resize-none bg-transparent p-3 font-mono leading-relaxed outline-none"
      ></textarea>
    {/if}

    <div
      bind:this={editorEl}
      class:hidden={rawMode}
      style="font-family: {fontFamily}; font-size: {fontSize}px; color: {palette.text}; caret-color: {palette.caretColor};"
      class="sticky-prose h-full p-3"
    ></div>
  </div>

  <!-- Noto Emoji Picker Popover -->
  {#if showEmojiPicker}
    <div class="absolute right-2 top-9 z-40">
      <NotoEmojiPicker
        isDark={palette.isDark}
        onSelect={insertEmoji}
        onClose={() => (showEmojiPicker = false)}
      />
    </div>
  {/if}

  <!-- :shortcode: Autocomplete Popover -->
  {#if acMatches.length > 0}
    <div class="absolute bottom-2 left-2 z-40" data-ac-len={acQueryLen}>
      <EmojiAutocomplete
        items={acMatches}
        selectedIndex={acIndex}
        isDark={palette.isDark}
        onSelect={applyAutocomplete}
      />
    </div>
  {/if}
</div>
