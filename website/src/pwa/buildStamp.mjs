import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

async function collectFiles(dir, prefix = '') {
  const entries = await readdir(dir, { withFileTypes: true });
  const results = [];
  for (const entry of entries) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...(await collectFiles(full, rel)));
    } else if (rel !== 'sw.js') {
      results.push({ rel, full });
    }
  }
  return results;
}

/**
 * Stamps `dist/sw.js` with a deterministic content hash of the static build output
 * so every real website update cleanly rolls the Service Worker cache version.
 */
export function pwaBuildStamp() {
  return {
    name: 'appdock-pwa-build-stamp',
    hooks: {
      'astro:build:done': async ({ dir, logger }) => {
        const distDir = fileURLToPath(dir);
        const swPath = path.join(distDir, 'sw.js');
        let swSource;
        try {
          swSource = await readFile(swPath, 'utf8');
        } catch {
          logger.warn('dist/sw.js not found; skipping PWA version stamp.');
          return;
        }

        const files = (await collectFiles(distDir)).sort((a, b) => a.rel.localeCompare(b.rel));
        const hash = createHash('sha256');
        for (const f of files) {
          hash.update(f.rel);
          if (f.rel.endsWith('.html') || f.rel.endsWith('.webmanifest') || f.rel.endsWith('.css')) {
            hash.update(await readFile(f.full));
          }
        }
        const stamp = hash.digest('hex').slice(0, 10);
        const stamped = swSource.replaceAll('__APPDOCK_PWA_VERSION__', stamp);
        await writeFile(swPath, stamped, 'utf8');
        logger.info(`Stamped dist/sw.js cache version: ${stamp}`);
      },
    },
  };
}
