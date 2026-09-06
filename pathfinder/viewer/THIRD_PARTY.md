# Viewer dependencies

`elk.bundled.js` is the unmodified browser bundle from `elkjs` 0.10.0,
distributed under the Eclipse Public License 2.0 in `ELK-LICENSE.md`.
The generated HTML includes both the bundle and the license text.

- Upstream source: https://github.com/kieler/elkjs/tree/0.10.0
- Release archive: https://registry.npmjs.org/elkjs/-/elkjs-0.10.0.tgz
- Archive member: `package/lib/elk.bundled.js`
- Bundle SHA-256: `48d338d5aeddd9503ccf1d12661c11b5d7d43c6afc5f66c7ddb2ea4170c0f6bf`

The viewer uses ELK without workers or a CDN so a generated file works
offline. Node.js and Playwright are test-only dependencies, pinned in
`package-lock.json`; they are not included in the viewer or needed to build it.
