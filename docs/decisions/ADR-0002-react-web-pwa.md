# ADR 0002 — React for the web PWA

Status: Accepted by the project owner on 2026-12-08.

The team prefers React for client development. Use React with TypeScript and Vite to build the web PWA. Keep the existing stylesheet and use Radix Dialog for modal keyboard navigation and Lucide React for icons.

Vite builds a client-rendered static app in `apps/web/build/`. A build plugin creates a versioned service worker that precaches the local shell. Its fetch handler serves the app navigation and known build assets. Peer requests remain in the existing transport layer and use the selected peers, including fail-closed routing when onion-only mode is enabled.

The existing IndexedDB schema, signed record format, signing identity vault, and media worker allow in-place upgrades at the same origin. Publish the updated service worker at the existing URL. The browser activates it after tabs controlled by the previous worker are closed. Moving to a different origin creates a separate IndexedDB store.

This decision applies to the web PWA. The Tauri desktop interface keeps its Svelte stack. The release gates in the [mainnet readiness brief](../development/MAINNET_READINESS.md) still apply.
