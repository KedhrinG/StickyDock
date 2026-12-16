import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const outDir = path.resolve("src-tauri/icons");
fs.mkdirSync(outDir, { recursive: true });

// CRC32 table for valid PNG chunks
const crcTable = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  crcTable[n] = c >>> 0;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const typeBuf = Buffer.from(type, "ascii");
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcInput = Buffer.concat([typeBuf, data]);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(crcInput), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // color type RGBA
  ihdr[10] = 0; // compression
  ihdr[11] = 0; // filter
  ihdr[12] = 0; // interlace

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    const rowStart = y * (stride + 1);
    raw[rowStart] = 0; // filter type 0
    rgba.copy(raw, rowStart + 1, y * stride, (y + 1) * stride);
  }

  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", compressed),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function renderStickyDockIcon(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const pad = size * 0.1;
  const x0 = pad;
  const y0 = pad;
  const x1 = size - pad;
  const y1 = size - pad;
  const w = x1 - x0;
  const h = y1 - y0;
  const radius = size * 0.14;
  const fold = size * 0.24;

  const setPixel = (px, py, r, g, b, a) => {
    if (px < 0 || py < 0 || px >= size || py >= size) return;
    const idx = (py * size + px) * 4;
    const alpha = a / 255;
    const inv = 1 - alpha;
    rgba[idx] = Math.round(r * alpha + rgba[idx] * inv);
    rgba[idx + 1] = Math.round(g * alpha + rgba[idx + 1] * inv);
    rgba[idx + 2] = Math.round(b * alpha + rgba[idx + 2] * inv);
    rgba[idx + 3] = Math.min(255, Math.round(a + rgba[idx + 3] * inv));
  };

  const inRoundedRect = (x, y, rx0, ry0, rx1, ry1, r) => {
    if (x < rx0 || x > rx1 || y < ry0 || y > ry1) return false;
    const cx = x < rx0 + r ? rx0 + r : x > rx1 - r ? rx1 - r : x;
    const cy = y < ry0 + r ? ry0 + r : y > ry1 - r ? ry1 - r : y;
    const dx = x - cx;
    const dy = y - cy;
    return dx * dx + dy * dy <= r * r;
  };

  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      const x = px + 0.5;
      const y = py + 0.5;

      // Soft drop shadow
      if (inRoundedRect(x, y - size * 0.03, x0, y0, x1, y1, radius)) {
        const foldCutShadow = x > x1 - fold && y > y1 - fold && (x - (x1 - fold)) + (y - (y1 - fold)) > fold;
        if (!foldCutShadow) {
          setPixel(px, py, 15, 23, 42, 42);
        }
      }

      // Main sticky note body (warm amber/yellow gradient)
      if (inRoundedRect(x, y, x0, y0, x1, y1, radius)) {
        const inFoldCut = x > x1 - fold && y > y1 - fold && (x - (x1 - fold)) + (y - (y1 - fold)) > fold;
        if (!inFoldCut) {
          const t = (y - y0) / h;
          let r = Math.round(254 - t * 6);
          let g = Math.round(240 - t * 28);
          let b = Math.round(138 - t * 62);

          // Top dock accent strip
          if (y < y0 + h * 0.18) {
            r = 245;
            g = 158;
            b = 11;
          }

          // Subtle ruled text lines
          const line1 = Math.abs(y - (y0 + h * 0.38)) < size * 0.025 && x > x0 + w * 0.16 && x < x1 - w * 0.2;
          const line2 = Math.abs(y - (y0 + h * 0.54)) < size * 0.025 && x > x0 + w * 0.16 && x < x1 - w * 0.34;
          const line3 = Math.abs(y - (y0 + h * 0.70)) < size * 0.025 && x > x0 + w * 0.16 && x < x1 - w * 0.45;
          if (line1 || line2 || line3) {
            r = 120;
            g = 83;
            b = 15;
          }

          setPixel(px, py, r, g, b, 255);

          // Folded corner flap
          const fx = x1 - fold;
          const fy = y1 - fold;
          if (x >= fx && y >= fy && (x - fx) + (y - fy) <= fold) {
            setPixel(px, py, 217, 119, 6, 255);
          }
        }
      }
    }
  }

  return encodePng(size, size, rgba);
}

function encodeIco(entries) {
  // ICONDIR header (6 bytes) + ICONDIRENTRY (16 bytes each)
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type 1 = ICO
  header.writeUInt16LE(entries.length, 4);

  let offset = 6 + entries.length * 16;
  const dirEntries = [];
  for (const { size, png } of entries) {
    const dir = Buffer.alloc(16);
    dir[0] = size >= 256 ? 0 : size;
    dir[1] = size >= 256 ? 0 : size;
    dir[2] = 0; // palette count
    dir[3] = 0; // reserved
    dir.writeUInt16LE(1, 4); // planes
    dir.writeUInt16LE(32, 6); // bpp
    dir.writeUInt32LE(png.length, 8);
    dir.writeUInt32LE(offset, 12);
    offset += png.length;
    dirEntries.push(dir);
  }

  return Buffer.concat([header, ...dirEntries, ...entries.map((e) => e.png)]);
}

const png32 = renderStickyDockIcon(32);
const png128 = renderStickyDockIcon(128);
const png256 = renderStickyDockIcon(256);
const ico = encodeIco([
  { size: 32, png: png32 },
  { size: 256, png: png256 },
]);

fs.writeFileSync(path.join(outDir, "32x32.png"), png32);
fs.writeFileSync(path.join(outDir, "128x128.png"), png128);
fs.writeFileSync(path.join(outDir, "128x128@2x.png"), png256);
fs.writeFileSync(path.join(outDir, "icon.ico"), ico);

console.log("Generated StickyDock icons in", outDir);
