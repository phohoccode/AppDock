/* AppDock Website Service Worker — zero-dependency, build-stamped PWA caching */
const CACHE_VERSION = '__APPDOCK_PWA_VERSION__';
const CORE_CACHE = `appdock-pwa-core-${CACHE_VERSION}`;
const RUNTIME_CACHE = `appdock-pwa-runtime-${CACHE_VERSION}`;

const PRECACHE_URLS = [
  '/',
  '/docs/',
  '/changelog/',
  '/vi/',
  '/vi/docs/',
  '/vi/changelog/',
  '/offline/',
  '/vi/offline/',
  '/manifest.webmanifest',
  '/favicon.png',
  '/icons/icon-192.png',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CORE_CACHE).then(async (cache) => {
      // Cache each core URL tolerantly so one transient error never aborts install.
      await Promise.all(
        PRECACHE_URLS.map(async (url) => {
          try {
            const response = await fetch(new Request(url, { cache: 'reload' }));
            if (response && response.ok && response.type === 'basic') {
              await cache.put(url, response);
            }
          } catch {
            // Skip individual transient fetch error during install
          }
        }),
      );
    }),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      const keys = await caches.keys();
      await Promise.all(
        keys
          .filter((key) => key.startsWith('appdock-pwa-') && key !== CORE_CACHE && key !== RUNTIME_CACHE)
          .map((key) => caches.delete(key)),
      );
      await self.clients.claim();
    })(),
  );
});

self.addEventListener('message', (event) => {
  if (event.data && event.data.type === 'SKIP_WAITING') {
    self.skipWaiting();
  }
});

function isImmutableAsset(pathname) {
  return (
    pathname.startsWith('/_astro/') ||
    pathname.startsWith('/assets/') ||
    pathname.startsWith('/icons/') ||
    pathname.endsWith('.woff2')
  );
}

function normalizeRouteKey(pathname) {
  if (!pathname || pathname === '/') return '/';
  return pathname.endsWith('/') ? pathname : `${pathname}/`;
}

async function matchCachedNavigation(url) {
  const normalized = normalizeRouteKey(url.pathname);
  const candidates = [normalized, url.pathname];
  for (const cacheName of [CORE_CACHE, RUNTIME_CACHE]) {
    const cache = await caches.open(cacheName);
    for (const candidate of candidates) {
      const hit = await cache.match(candidate, { ignoreSearch: true });
      if (hit) return hit;
    }
  }
  const fallback = url.pathname === '/vi' || url.pathname.startsWith('/vi/') ? '/vi/offline/' : '/offline/';
  const core = await caches.open(CORE_CACHE);
  return (
    (await core.match(fallback)) ||
    (await core.match('/offline/')) ||
    new Response('Offline', { status: 503, headers: { 'Content-Type': 'text/plain; charset=utf-8' } })
  );
}

self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET') return;

  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname === '/sw.js') return;

  // 1. HTML Navigations: Network-First (always fresh online, full offline fallback)
  if (request.mode === 'navigate') {
    event.respondWith(
      (async () => {
        try {
          const networkResponse = await fetch(request);
          if (networkResponse && networkResponse.ok && networkResponse.type === 'basic') {
            const cache = await caches.open(CORE_CACHE);
            const routeKey = normalizeRouteKey(url.pathname);
            cache.put(routeKey, networkResponse.clone()).catch(() => {});
          }
          return networkResponse;
        } catch {
          return matchCachedNavigation(url);
        }
      })(),
    );
    return;
  }

  // 2. Immutable hashed assets (/_astro/*, fonts, icons): Cache-First
  if (isImmutableAsset(url.pathname)) {
    event.respondWith(
      (async () => {
        const cache = await caches.open(RUNTIME_CACHE);
        const cached = await cache.match(request);
        if (cached) return cached;
        const networkResponse = await fetch(request);
        if (networkResponse && networkResponse.ok && networkResponse.type === 'basic') {
          cache.put(request, networkResponse.clone()).catch(() => {});
        }
        return networkResponse;
      })(),
    );
    return;
  }

  // 3. Other same-origin static files (manifest, favicon, og-image): Stale-While-Revalidate
  event.respondWith(
    (async () => {
      const cache = await caches.open(RUNTIME_CACHE);
      const cached = await cache.match(request);
      const fetchPromise = fetch(request)
        .then((networkResponse) => {
          if (networkResponse && networkResponse.ok && networkResponse.type === 'basic') {
            cache.put(request, networkResponse.clone()).catch(() => {});
          }
          return networkResponse;
        })
        .catch(() => cached);
      return cached || fetchPromise;
    })(),
  );
});
