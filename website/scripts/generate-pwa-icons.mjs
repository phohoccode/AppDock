import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const srcLogo = path.join(rootDir, 'src', 'assets', 'logo.png');
const outDir = path.join(rootDir, 'public', 'icons');

const DARK_BG = { r: 9, g: 11, b: 14, alpha: 1 }; // #090B0E

await mkdir(outDir, { recursive: true });

// 1. Standard transparent-corner PNG icons (purpose: "any")
for (const size of [192, 512]) {
  await sharp(srcLogo)
    .resize(size, size, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .png({ compressionLevel: 9, palette: false })
    .toFile(path.join(outDir, `icon-${size}.png`));
}

// 2. Maskable 512x512 icon (logo centered inside 76% safe zone over #090B0E canvas)
const maskableInner = await sharp(srcLogo)
  .resize(388, 388, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
  .png()
  .toBuffer();

await sharp({
  create: {
    width: 512,
    height: 512,
    channels: 4,
    background: DARK_BG,
  },
})
  .composite([{ input: maskableInner, gravity: 'center' }])
  .png({ compressionLevel: 9 })
  .toFile(path.join(outDir, 'icon-maskable-512.png'));

// 3. Apple Touch Icon 180x180 (opaque #090B0E background, slight breathing room)
const appleInner = await sharp(srcLogo)
  .resize(152, 152, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
  .png()
  .toBuffer();

await sharp({
  create: {
    width: 180,
    height: 180,
    channels: 4,
    background: DARK_BG,
  },
})
  .composite([{ input: appleInner, gravity: 'center' }])
  .png({ compressionLevel: 9 })
  .toFile(path.join(outDir, 'apple-touch-icon.png'));

console.log('Generated PWA icons in website/public/icons/: icon-192.png, icon-512.png, icon-maskable-512.png, apple-touch-icon.png');
