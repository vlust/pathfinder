// Bundle the viewer, the library explorer and the workspace, each into one
// script, the look the viewer and the explorer share into one stylesheet,
// and the workspace's own on the same tokens into another: what `pf-build`
// inlines into the self-contained pages it writes. `node build.mjs [outdir]`, `dist` by
// default; `cargo build` runs it from pf-build's build script.
//
// `node build.mjs --watch` (`npm run dev`) rebundles into `dist` on every
// save. With `PF_VIEWER` naming this directory, `pf build` and `pf watch`
// assemble pages from `dist` instead of the viewer built into `pf`, and a
// page `pf watch` serves reloads itself when the bundle changes.
import {mkdirSync} from "node:fs";
import {resolve} from "node:path";
import {context} from "esbuild";

const here = import.meta.dirname;
const watch = process.argv.includes("--watch");
const out = resolve(process.argv.slice(2).find(arg => !arg.startsWith("--")) ?? `${here}/dist`);
mkdirSync(out, {recursive: true});

const shared = {
  bundle: true,
  minify: true,
  target: "es2022",
  logLevel: watch ? "info" : "warning",
  legalComments: "none",
};
const builds = await Promise.all([
  context({
    ...shared,
    stdin: {
      contents: '@import "./theme.css";\n@import "./viewer.css";\n@import "./src/manufacturing/style.css";',
      resolveDir: here,
      loader: "css",
    },
    outfile: `${out}/manufacturing.css`,
  }),
  context({
    ...shared,
    entryPoints: {
      viewer: `${here}/src/app.ts`,
      manufacturing: `${here}/src/manufacturing/app.tsx`,
      explorer: `${here}/src/explorer.ts`,
      workspace: `${here}/src/workspace/app.tsx`,
    },
    outdir: out,
    format: "iife",
    platform: "browser",
    jsx: "automatic",
    jsxImportSource: "preact",
  }),
  context({
    ...shared,
    stdin: {contents: '@import "./theme.css";\n@import "./viewer.css";\n', resolveDir: here, loader: "css"},
    outfile: `${out}/viewer.css`,
  }),
  context({
    ...shared,
    stdin: {contents: '@import "./theme.css";\n@import "./workspace.css";\n', resolveDir: here, loader: "css"},
    outfile: `${out}/workspace.css`,
  }),
]);
if (watch) {
  // A stylesheet read through stdin is not watched by esbuild: its own
  // imports are, once it has been built from them.
  await Promise.all(builds.map(one => one.watch()));
} else {
  await Promise.all(builds.map(one => one.rebuild()));
  await Promise.all(builds.map(one => one.dispose()));
}
