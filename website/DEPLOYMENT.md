# AppDock Website — Build, Asset Refresh & Cloudflare Pages Deployment

This directory contains the standalone static-first product website for **AppDock**, built with **Astro 5 + React 19 + TypeScript + Tailwind CSS v4**. It does not modify or depend at runtime on Rust Core, ADB Engine, Safety Engine, or the desktop Tauri binary.

---

## 1. Local Development & Preview

```bash
cd website
npm ci
npm run dev       # http://localhost:4321/
```

Production static build & local preview:

```bash
npm run check     # astro check + tsc --noEmit
npm run build     # outputs static files to website/dist/
npm run preview   # serves website/dist/ at http://localhost:4321/
```

> **Release Metadata (`src/lib/releases.ts`):** At build time, Astro queries `https://api.github.com/repos/phohoccode/AppDock/releases/latest` and parses real `SHA256SUMS.txt` checksums. If no GitHub Release exists yet (or `APPDOCK_OFFLINE_BUILD=1` is set), the site cleanly falls back to the repository version in `../ui/package.json` and `../CHANGELOG.md` without fabricating download URLs or hashes.

---

## 2. Refreshing Desktop UI Screenshots Automatically

Whenever `ui/` changes, rebuild the desktop frontend once (`npm --prefix ui run build`) and run:

```bash
npm --prefix website run refresh-assets
```

What this runs:
1. `scripts/capture-screenshots.mjs` serves `../ui/dist` on an ephemeral `127.0.0.1` port, launches headless Microsoft Edge / Chrome via CDP with deterministic mock device data (never touching `ui/` or `crates/`), and overwrites all 9 Retina (`2560×1600`) screenshots in `website/src/assets/screenshots/`.
2. `scripts/generate-og.mjs` regenerates `website/public/og-image.png` (`1200×630`) from the fresh `apps-dark.png` capture and `logo.png`.

You can override the browser executable path via `APPDOCK_BROWSER=/path/to/chrome-or-edge`.

---

## 3. Deploying to Cloudflare Pages (Static Output)

Cloudflare Pages builds and hosts `website/dist/` globally with zero serverless functions required.

### Option A — Git Integration (Recommended)

1. Open **Cloudflare Dashboard → Workers & Pages → Create → Pages → Connect to Git**.
2. Select repository `phohoccode/AppDock` (branch `main`).
3. Configure build settings:
   - **Framework preset:** `Astro`
   - **Root directory:** `website`
   - **Build command:** `npm run build`
   - **Build output directory:** `dist`
4. Add Environment Variables:
   - `NODE_VERSION` = `22`
   - `SITE_URL` = `https://your-custom-domain.example` (used for canonical URLs, `hreflang`, Open Graph, and `sitemap-index.xml`)
   - *(Optional)* `GITHUB_TOKEN` = read-only GitHub token to avoid anonymous API rate limits when fetching GitHub Releases metadata during CI builds.
5. Deploy. `website/public/_headers` is automatically applied by Cloudflare Pages for immutable `/_astro/*` caching and security headers (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`).

### Option B — Direct Wrangler CLI Upload (Manual)

```bash
npm --prefix website run build
npx wrangler pages deploy website/dist --project-name appdock
```

---

## 4. Progressive Web App (PWA) Support

The website ships with zero-dependency PWA support tailored for static Cloudflare Pages hosting:
- **Manifest & Icons:** `public/manifest.webmanifest` + `public/icons/{icon-192,icon-512,icon-maskable-512,apple-touch-icon}.png` (regenerable anytime via `npm --prefix website run pwa-icons`).
- **Build-Stamped Service Worker:** `public/sw.js` is automatically stamped during `astro build` (`src/pwa/buildStamp.mjs`) with a deterministic content hash so cache rotation only triggers when built output changes.
- **Offline Caching:** Network-First for HTML routes (EN & VI Home, Docs, Changelog + `/offline/` & `/vi/offline/` fallback), Cache-First for immutable `/_astro/*` assets, fonts, and icons.
- **Headers:** `public/_headers` serves `/sw.js` with `Cache-Control: no-cache, no-store, must-revalidate` and `/manifest.webmanifest` with `application/manifest+json`.

---

## 5. Pre-Publish Verification Checklist

Confirm these items before making the site public:

- [ ] Set `SITE_URL` to the final production domain (update `website/public/robots.txt` `Sitemap:` URL if using a custom domain instead of `https://appdock.pages.dev`).
- [ ] Publish the first tagged GitHub Release (`v1.0.0`) with `AppDock-v1.0.0-windows-x86_64.zip` and `SHA256SUMS.txt` via `.github/workflows/release.yml`, then trigger a Pages rebuild so the Download section switches automatically from pre-release mode to live direct ZIP + SHA-256 display.
- [ ] Verify no fake benchmarks, stars, download counters, testimonials, or unsupported macOS/Linux installers appear on EN or VI pages.
- [ ] Re-run `npm --prefix website run refresh-assets` after any major desktop UI change.
