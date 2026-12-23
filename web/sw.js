// Next's service worker: what makes the page open without a connection.
//
// The strategy is network first, cache second. A cached WebAssembly bundle that is one version behind
// is worse than a slow load: the app would keep running old code with new data. So every request is
// tried on the network, the answer is kept, and the cache is only read when the network says no — the
// aeroplane, the métro, a dead Wi-Fi.
//
// CACHE_VERSION is rewritten at every build by the pipeline, which is what retires the old cache.

const CACHE_VERSION = "__BUILD_VERSION__";
const CACHE = `next-${CACHE_VERSION}`;

// Everything the page is made of, listed at build time by web/patch-index.py. It is taken in during
// the install, so the very first visit is enough: close the tab, lose the network, open Next again.
const PRECACHE = __PRECACHE__;

self.addEventListener("install", (event) => {
  // The new worker takes over as soon as it is ready: a reload is enough to get the new version.
  self.skipWaiting();
  event.waitUntil(
    (async () => {
      const cache = await caches.open(CACHE);
      // One file at a time: a single missing one must not throw the whole install away.
      await Promise.allSettled(PRECACHE.map((path) => cache.add(new Request(path, { cache: "reload" }))));
    })(),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(names.filter((name) => name !== CACHE).map((name) => caches.delete(name)));
      await self.clients.claim();
    })(),
  );
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  // Only our own files, and only plain reads: nothing else belongs in this cache.
  if (request.method !== "GET" || new URL(request.url).origin !== self.location.origin) {
    return;
  }
  event.respondWith(
    (async () => {
      try {
        const fresh = await fetch(request);
        if (fresh && fresh.status === 200 && fresh.type === "basic") {
          const cache = await caches.open(CACHE);
          cache.put(request, fresh.clone());
        }
        return fresh;
      } catch (error) {
        const cached = await caches.match(request);
        if (cached) {
          return cached;
        }
        // A page asked for while offline: the app shell is the best answer, under either of the two
        // names it is cached as (the directory, and the file itself).
        if (request.mode === "navigate") {
          const shell = (await caches.match("./")) || (await caches.match("./index.html"));
          if (shell) {
            return shell;
          }
        }
        throw error;
      }
    })(),
  );
});
