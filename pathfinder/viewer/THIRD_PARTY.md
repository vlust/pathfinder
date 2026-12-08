# Viewer dependencies

Preact and `@preact/signals` (MIT) and UI SDK (Apache-2.0) are bundled into
the viewer's script, so a generated file works offline; esbuild, TypeScript
and Biome build and check it, and Playwright runs its tests. All are pinned
in `package-lock.json`, and Node.js is needed to build `pf`.
