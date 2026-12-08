// Bundle the viewer and the library explorer, each into one script, and
// their shared look into one stylesheet: what `pf-build` inlines into the
// self-contained pages it writes. `node build.mjs [outdir]`, `dist` by
// default; `cargo build` runs it from pf-build's build script.
import {mkdirSync} from "node:fs";
import {resolve} from "node:path";
import {build} from "esbuild";

const here = import.meta.dirname;
const out = resolve(process.argv[2] ?? `${here}/dist`);
mkdirSync(out, {recursive: true});

const shared = {
  bundle: true,
  minify: true,
  target: "es2022",
  logLevel: "warning",
  legalComments: "none",
  // The vendored ELK bundle is used as it is published.
  logOverride: {"equals-negative-zero": "silent"},
};
await Promise.all([
  build({
    ...shared,
    entryPoints: {viewer: `${here}/src/app.ts`, explorer: `${here}/src/explorer.ts`},
    outdir: out,
    format: "iife",
    platform: "browser",
    jsx: "automatic",
    jsxImportSource: "preact",
  }),
  build({
    ...shared,
    stdin: {contents: '@import "./theme.css";\n@import "./viewer.css";\n', resolveDir: here, loader: "css"},
    outfile: `${out}/viewer.css`,
  }),
]);
