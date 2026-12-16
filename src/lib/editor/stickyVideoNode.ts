import { mergeAttributes, Node } from "@tiptap/core";
import { mediaUrl } from "./mediaPipeline";

export interface StickyVideoAttrs {
  sha256: string;
  posterSha256: string | null;
  mimeType: string;
  title: string;
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    stickyVideo: {
      setStickyVideo: (attrs: StickyVideoAttrs) => ReturnType;
    };
  }
}

/**
 * Memory-safe lazy video node:
 * Renders ONLY a static poster thumbnail by default, mounts `<video>` on user click,
 * and unloads video memory on window blur or document hide.
 */
export const StickyVideoNode = Node.create({
  name: "stickyVideo",
  group: "block",
  atom: true,
  draggable: true,

  addAttributes() {
    return {
      sha256: { default: "" },
      posterSha256: { default: null },
      mimeType: { default: "video/mp4" },
      title: { default: "Video" },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-sticky-video="true"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      "div",
      mergeAttributes(HTMLAttributes, { "data-sticky-video": "true" }),
    ];
  },

  addCommands() {
    return {
      setStickyVideo:
        (attrs) =>
        ({ commands }) =>
          commands.insertContent({
            type: this.name,
            attrs,
          }),
    };
  },

  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("div");
      dom.className =
        "sticky-video-wrapper relative my-2 overflow-hidden rounded-lg border border-black/15 bg-slate-950/90";
      dom.contentEditable = "false";

      let activeVideo: HTMLVideoElement | null = null;
      const sha256 = String(node.attrs.sha256 || "");
      const posterSha = node.attrs.posterSha256 ? String(node.attrs.posterSha256) : null;
      const title = String(node.attrs.title || "Video");

      const unloadVideo = () => {
        if (activeVideo) {
          activeVideo.pause();
          activeVideo.removeAttribute("src");
          activeVideo.load();
          activeVideo.remove();
          activeVideo = null;
        }
        renderPoster();
      };

      const renderPoster = () => {
        dom.innerHTML = "";

        const container = document.createElement("button");
        container.type = "button";
        container.title = `Click to play ${title}`;
        container.className =
          "group relative flex w-full items-center justify-center overflow-hidden bg-slate-900 text-white focus:outline-none";
        container.style.minHeight = "120px";

        if (posterSha) {
          const img = document.createElement("img");
          img.src = mediaUrl(posterSha);
          img.alt = title;
          img.loading = "lazy";
          img.className = "max-h-56 w-full object-cover opacity-90 transition group-hover:opacity-100";
          container.appendChild(img);
        } else {
          const fallback = document.createElement("div");
          fallback.className = "py-10 text-xs text-slate-300";
          fallback.textContent = title;
          container.appendChild(fallback);
        }

        const overlay = document.createElement("div");
        overlay.className =
          "absolute inset-0 flex flex-col items-center justify-center gap-1 bg-black/25 transition group-hover:bg-black/35";

        const playCircle = document.createElement("span");
        playCircle.className =
          "flex h-10 w-10 items-center justify-center rounded-full bg-amber-400 text-slate-950 shadow-lg transition group-hover:scale-105";
        playCircle.textContent = "▶";

        const caption = document.createElement("span");
        caption.className = "rounded bg-black/60 px-2 py-0.5 text-[10px] font-medium text-white";
        caption.textContent = "Click to play";

        overlay.appendChild(playCircle);
        overlay.appendChild(caption);
        container.appendChild(overlay);

        container.addEventListener("click", (ev) => {
          ev.preventDefault();
          ev.stopPropagation();
          mountVideo();
        });

        dom.appendChild(container);
      };

      const mountVideo = () => {
        if (!sha256) return;
        dom.innerHTML = "";
        const video = document.createElement("video");
        video.src = mediaUrl(sha256);
        video.controls = true;
        video.autoplay = true;
        video.playsInline = true;
        video.className = "max-h-64 w-full bg-black";
        if (posterSha) {
          video.poster = mediaUrl(posterSha);
        }
        activeVideo = video;
        dom.appendChild(video);
      };

      const onWindowBlur = () => unloadVideo();
      const onVisibilityChange = () => {
        if (document.hidden) unloadVideo();
      };

      window.addEventListener("blur", onWindowBlur);
      document.addEventListener("visibilitychange", onVisibilityChange);

      renderPoster();

      return {
        dom,
        destroy() {
          window.removeEventListener("blur", onWindowBlur);
          document.removeEventListener("visibilitychange", onVisibilityChange);
          if (activeVideo) {
            activeVideo.pause();
            activeVideo.removeAttribute("src");
            activeVideo.load();
            activeVideo = null;
          }
        },
      };
    };
  },
});
