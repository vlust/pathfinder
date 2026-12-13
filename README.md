# Pathfinder

Describe a hardware system in Starlark. Pathfinder turns its electrical and
fluidic connections into schematics, cabinet layouts, wiring and cut lists,
and a bill of materials. An offline viewer lets you trace connections and
review validation findings.

[Interactive demo](https://vlust.github.io/pathfinder/) · [Examples](examples/) · [Design vision](docs/vision.md)

Pathfinder is experimental. APIs and file formats may change without notice.

## Try it

Use stable Rust and Node.js 22, or run `nix develop`. From the repository
root, build the [relay cabinet](examples/relay-cabinet/plant.star).

```sh
pathfinder/run build examples/relay-cabinet/plant.star -o out/relay-cabinet
```

Open `out/relay-cabinet/index.html` in your browser. Select relay `KA1` to
inspect its coil and contact wiring.

Run `pathfinder/run develop` to explore the examples with live updates,
`pathfinder/run new ~/purge-bench` to start a project, or
`pathfinder/run --help` for all commands.

[Parts catalogue](libraries/hardware/) · [Standard library](pathfinder/std/) · [Claude Code skills](plugin/skills/) · [Build and test](.github/workflows/pathfinder.yml)

## Credits and licence

Board support builds on [Diode](https://diode.computer)'s
[Zener](https://docs.pcb.new), [pcb](https://github.com/diodeinc/pcb)
and [Foxtrot fork](https://github.com/diodeinc/foxtrot).

Pathfinder uses the [MIT licence](LICENSE). Separate licences cover
[viewer dependencies](pathfinder/viewer/THIRD_PARTY.md),
[fonts](pathfinder/viewer/fonts/), KiCad symbols in the
[standard library](pathfinder/std/symbols/LICENSE) and
[parts catalogue](libraries/hardware/symbols/LICENSE), and
[footprints](libraries/hardware/footprints/LICENSE).
