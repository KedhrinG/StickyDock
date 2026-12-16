import { api } from "../api/tauri";
import type { MediaAsset } from "../api/types";

/**
 * Custom Tauri protocol URL served by `src-tauri/src/media.rs`.
 * Note: Tauri maps custom scheme `sdmedia` on Windows WebView2 to `http://sdmedia.localhost/<sha256>`.
 */
export function mediaUrl(sha256: string): string {
  return `http://sdmedia.localhost/${sha256}`;
}

export function extractShaFromMediaUrl(src: string | null | undefined): string | null {
  if (!src) return null;
  const match = src.match(/(?:http:\/\/sdmedia\.localhost\/|sdmedia:\/\/|sdmedia:)([0-9a-fA-F]{64})/);
  return match ? match[1].toLowerCase() : null;
}

async function blobToBase64(blob: Blob): Promise<string> {
  const buf = await blob.arrayBuffer();
  const bytes = new Uint8Array(buf);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

function extFromMime(mime: string, fallback = "bin"): string {
  const map: Record<string, string> = {
    "image/webp": "webp",
    "image/png": "png",
    "image/jpeg": "jpg",
    "image/gif": "gif",
    "image/svg+xml": "svg",
    "video/mp4": "mp4",
    "video/webm": "webm",
    "video/quicktime": "mov",
  };
  return map[mime.toLowerCase()] ?? fallback;
}

function loadImageElement(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = (err) => reject(err);
    img.src = url;
  });
}

export interface ProcessedImageResult {
  asset: MediaAsset;
  originalBytes: number;
  compressedBytes: number;
  compressedToWebp: boolean;
}

export async function processAndUploadImage(
  file: Blob,
  noteId: string,
  compressToWebp: boolean,
  quality: number,
): Promise<ProcessedImageResult> {
  const mime = file.type || "image/png";
  const skipWebp = mime === "image/gif" || mime === "image/svg+xml";

  let finalBlob: Blob = file;
  let finalMime = mime;
  let width: number | null = null;
  let height: number | null = null;
  let compressedToWebp = false;

  if (!skipWebp) {
    const objUrl = URL.createObjectURL(file);
    try {
      const img = await loadImageElement(objUrl);
      const maxDim = 2400;
      const scale = Math.min(1, maxDim / Math.max(img.naturalWidth || 1, img.naturalHeight || 1));
      width = Math.max(1, Math.round(img.naturalWidth * scale));
      height = Math.max(1, Math.round(img.naturalHeight * scale));

      if (compressToWebp) {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.drawImage(img, 0, 0, width, height);
          const webpBlob = await new Promise<Blob | null>((resolve) =>
            canvas.toBlob((b) => resolve(b), "image/webp", Math.min(0.95, Math.max(0.5, quality))),
          );
          if (webpBlob && (webpBlob.size < file.size || scale < 1)) {
            finalBlob = webpBlob;
            finalMime = "image/webp";
            compressedToWebp = true;
          }
        }
      }
    } finally {
      URL.revokeObjectURL(objUrl);
    }
  }

  const base64 = await blobToBase64(finalBlob);
  const asset = await api.storeMediaAsset({
    noteId,
    dataBase64: base64,
    ext: extFromMime(finalMime, "webp"),
    mimeType: finalMime,
    width,
    height,
  });

  return {
    asset,
    originalBytes: file.size,
    compressedBytes: asset.byteSize,
    compressedToWebp,
  };
}

async function captureVideoPoster(
  file: Blob,
): Promise<{ posterBlob: Blob | null; width: number | null; height: number | null }> {
  const objUrl = URL.createObjectURL(file);
  const video = document.createElement("video");
  video.muted = true;
  video.playsInline = true;
  video.preload = "metadata";

  try {
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Video metadata timeout")), 5000);
      video.onloadeddata = () => {
        clearTimeout(timer);
        resolve();
      };
      video.onerror = () => {
        clearTimeout(timer);
        reject(new Error("Video decode error"));
      };
      video.src = objUrl;
    });

    const targetTime = Math.min(0.1, Number.isFinite(video.duration) ? video.duration * 0.1 : 0);
    if (targetTime > 0) {
      video.currentTime = targetTime;
      await new Promise<void>((resolve) => {
        const t = setTimeout(resolve, 400);
        video.onseeked = () => {
          clearTimeout(t);
          resolve();
        };
      });
    }

    const w = video.videoWidth || 640;
    const h = video.videoHeight || 360;
    const scale = Math.min(1, 960 / Math.max(w, h));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(w * scale));
    canvas.height = Math.max(1, Math.round(h * scale));
    const ctx = canvas.getContext("2d");
    let posterBlob: Blob | null = null;
    if (ctx) {
      ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
      posterBlob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob((b) => resolve(b), "image/webp", 0.8),
      );
    }

    return { posterBlob, width: w, height: h };
  } catch {
    return { posterBlob: null, width: null, height: null };
  } finally {
    // Immediately unload offscreen video decoder RAM
    video.pause();
    video.removeAttribute("src");
    video.load();
    URL.revokeObjectURL(objUrl);
  }
}

export async function processAndUploadVideo(
  file: File,
  noteId: string,
): Promise<MediaAsset> {
  const { posterBlob, width, height } = await captureVideoPoster(file);
  let posterSha256: string | null = null;

  if (posterBlob) {
    const posterBase64 = await blobToBase64(posterBlob);
    const posterAsset = await api.storeMediaAsset({
      noteId,
      dataBase64: posterBase64,
      ext: "webp",
      mimeType: "image/webp",
      width,
      height,
    });
    posterSha256 = posterAsset.sha256;
  }

  const videoBase64 = await blobToBase64(file);
  const mime = file.type || "video/mp4";
  const extFromName = file.name.split(".").pop()?.toLowerCase();
  const ext = extFromName || extFromMime(mime, "mp4");

  return api.storeMediaAsset({
    noteId,
    dataBase64: videoBase64,
    ext,
    mimeType: mime,
    width,
    height,
    posterSha256,
  });
}
