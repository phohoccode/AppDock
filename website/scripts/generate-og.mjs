import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const screenshotPath = path.join(rootDir, 'src', 'assets', 'screenshots', 'apps-dark.png');
const logoPath = path.join(rootDir, 'src', 'assets', 'logo.png');
const outPath = path.join(rootDir, 'public', 'og-image.png');

const WIDTH = 1200;
const HEIGHT = 630;

// Resize real desktop capture and logo
const appFrame = await sharp(screenshotPath)
  .resize(740, 462, { fit: 'cover', position: 'top' })
  .png()
  .toBuffer();

const logoBuf = await sharp(logoPath).resize(44, 44).png().toBuffer();

// Crisp editorial SVG background & typography layer
const backdropSvg = Buffer.from(`
<svg width="${WIDTH}" height="${HEIGHT}" viewBox="0 0 ${WIDTH} ${HEIGHT}" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <radialGradient id="glow" cx="55%" cy="0%" r="75%">
      <stop offset="0%" stop-color="#2DD4BF" stop-opacity="0.16" />
      <stop offset="100%" stop-color="#090B0E" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="frameBorder" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#323A45" />
      <stop offset="100%" stop-color="#1E242C" />
    </linearGradient>
  </defs>
  <rect width="${WIDTH}" height="${HEIGHT}" fill="#090B0E" />
  <rect width="${WIDTH}" height="${HEIGHT}" fill="url(#glow)" />

  <!-- Left Editorial Column -->
  <text x="112" y="99" fill="#FAFAFA" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="26" font-weight="650" letter-spacing="-0.5">AppDock</text>

  <rect x="56" y="148" width="248" height="32" rx="16" fill="#11151B" stroke="#252B33" />
  <circle cx="74" cy="164" r="4" fill="#2DD4BF" />
  <text x="88" y="169" fill="#D4D8DF" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="13.5" font-weight="500">Manage smarter. Debloat safer.</text>

  <text x="56" y="252" fill="#FAFAFA" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="52" font-weight="700" letter-spacing="-1.6">Your Android.</text>
  <text x="56" y="312" fill="#D4D8DF" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="52" font-weight="700" letter-spacing="-1.6">Your rules.</text>

  <text x="56" y="370" fill="#98A1AE" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="18.5" font-weight="400">Open-source Android app manager</text>
  <text x="56" y="398" fill="#98A1AE" font-family="Segoe UI, Inter, Arial, sans-serif" font-size="18.5" font-weight="400">&amp; debloater built with Rust and Tauri.</text>

  <line x1="56" y1="454" x2="395" y2="454" stroke="#252B33" />
  <text x="56" y="488" fill="#2DD4BF" font-family="Consolas, monospace" font-size="14" font-weight="600">NO ROOT · LOCAL-FIRST · ZERO TELEMETRY</text>
  <text x="56" y="518" fill="#98A1AE" font-family="Consolas, monospace" font-size="13.5">Windows 10/11 · MIT / Apache-2.0</text>

  <!-- Right Screenshot Outer Frame -->
  <rect x="444" y="80" width="748" height="470" rx="14" fill="#11151B" stroke="url(#frameBorder)" stroke-width="1.5" />
</svg>
`);

await sharp(backdropSvg)
  .composite([
    { input: logoBuf, left: 56, top: 68 },
    { input: appFrame, left: 448, top: 84 },
  ])
  .png({ compressionLevel: 9 })
  .toFile(outPath);

console.log(`Generated ${outPath} (${WIDTH}x${HEIGHT})`);
