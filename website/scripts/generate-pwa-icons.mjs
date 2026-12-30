import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const srcLogo = path.join(rootDir, 'src', 'assets', 'logo.png');
const outDir = path.join(rootDir, 'public', 'icons');

/**
 * Full-bleed vertical gradient matching the exact top-to-bottom blue of logo.png
 * (#1389ff -> #0a7cee -> #016fe3) so iOS apple-touch-icon and Android maskable
 * icons have zero dark border or double-rounded corner artifacts.
 */
function createBlueGradientCanvas(size) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
  <defs>
    <linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#1389ff" />
      <stop offset="50%" stop-color="#0a7cee" />
      <stop offset="100%" stop-color="#016fe3" />
    </linearGradient>
  </defs>
  <rect width="${size}" height="${size}" fill="url(#g)" />
</svg>`;
  return Buffer.from(svg, 'utf8');
}

/**
 * Extracts only the crisp anti-aliased white AppDock emblem from logo.png
 * (ignoring the outer rounded squircle alpha boundary so there is zero seam/halo
 * when composited onto full-bleed iOS/Android canvases).
 */
async function extractWhiteEmblemPng() {
  const { data, info } = await sharp(srcLogo)
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });

  const out = Buffer.alloc(info.width * info.height * 4);
  for (let y = 0; y < info.height; y++) {
    for (let x = 0; x < info.width; x++) {
      const idx = (y * info.width + x) * 4;
      const r = data[idx];
      const a = data[idx + 3];
      // Outside the inner emblem region or non-opaque squircle rim -> fully transparent
      if (a < 250 || x < 42 || x > info.width - 42 || y < 32 || y > info.height - 32) {
        continue;
      }
      // Inside the opaque blue squircle, background blue has R <= 22 while white emblem has R = 255.
      const normalized = Math.max(0, Math.min(255, Math.round(((r - 22) / (255 - 22)) * 255)));
      if (normalized > 0) {
        out[idx] = 255;
        out[idx + 1] = 255;
        out[idx + 2] = 255;
        out[idx + 3] = normalized;
      }
    }
  }

  return sharp(out, {
    raw: { width: info.width, height: info.height, channels: 4 },
  })
    .png()
    .toBuffer();
}

await mkdir(outDir, { recursive: true });
const whiteEmblem = await extractWhiteEmblemPng();

// 1. Standard transparent-corner PNG icons (purpose: "any")
for (const size of [192, 512]) {
  await sharp(srcLogo)
    .resize(size, size, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .png({ compressionLevel: 9, palette: false })
    .toFile(path.join(outDir, `icon-${size}.png`));
}

// 2. Maskable 512x512 icon (opaque full-bleed blue gradient, emblem scaled safely inside 80% circle)
const maskableEmblem = await sharp(whiteEmblem)
  .resize(448, 448, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
  .png()
  .toBuffer();

await sharp(createBlueGradientCanvas(512))
  .composite([{ input: maskableEmblem, gravity: 'center' }])
  .removeAlpha()
  .png({ compressionLevel: 9 })
  .toFile(path.join(outDir, 'icon-maskable-512.png'));

// 3. Apple Touch Icon 180x180 (opaque full-bleed blue gradient, zero black border — iOS masks to squircle)
const appleEmblem = await sharp(whiteEmblem)
  .resize(180, 180, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
  .png()
  .toBuffer();

await sharp(createBlueGradientCanvas(180))
  .composite([{ input: appleEmblem, gravity: 'center' }])
  .removeAlpha()
  .png({ compressionLevel: 9 })
  .toFile(path.join(outDir, 'apple-touch-icon.png'));

console.log('Generated seamless full-bleed PWA icons in website/public/icons/');
