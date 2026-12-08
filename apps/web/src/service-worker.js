// The build prepends the versioned shell manifest.
const cacheName = `anonchamed-shell-${shell.version}`;
const scope = new URL(self.registration.scope);
const indexUrl = new URL('index.html', scope);
const assets = new Set(shell.files.map((file) => new URL(file, scope).href));

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(cacheName).then((cache) => cache.addAll([...assets])));
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    for (const key of await caches.keys()) {
      if (key.startsWith('anonchamed-shell-') && key !== cacheName) await caches.delete(key);
    }
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  const appNavigation = request.mode === 'navigate' && url.origin === scope.origin && (
    url.pathname === scope.pathname || url.pathname === indexUrl.pathname
  );
  if (!appNavigation && !assets.has(url.href)) return;
  const cacheUrl = appNavigation ? indexUrl.href : url.href;
  event.respondWith(caches.open(cacheName).then(async (cache) =>
    (await cache.match(cacheUrl)) ?? fetch(request)
  ));
});
