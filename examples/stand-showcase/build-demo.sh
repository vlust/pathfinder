#!/usr/bin/env bash
# Rebuild reproducible baseline and comparisons, without modifying source files.
set -euo pipefail
repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_dir"
pf() { bash pathfinder/run "$@"; }
source_file=examples/stand-showcase/plant.star
baseline=out/stand-showcase/design.json
pf build "$source_file" -o out/stand-showcase
pf build "$source_file" --config second_probe=true --against "$baseline" -o out/stand-showcase-added
pf build "$source_file" --config include_position=false --against "$baseline" -o out/stand-showcase-removed
pf build "$source_file" --config CAB-1.vent_channel=3 --config W-FIELD-1.longer=true --config larger_tank=true --against "$baseline" -o out/stand-showcase-revised
pf connections "$baseline" > out/stand-showcase/connections.json
pf cutlist "$baseline" > out/stand-showcase/cutlist.json
pf bom "$baseline" > out/stand-showcase/bom.json
pf findings "$baseline" > out/stand-showcase/findings.json
