"use strict";

const design = JSON.parse(document.getElementById("design").textContent);
document.title = `${design.root} — Pathfinder`;
document.getElementById("summary").textContent =
  `${design.root}: ${design.instances.length} instances, ${design.ports.length} ports, ` +
  `${design.nets.length} nets, ${design.segments.length} segments, ${design.nodes.length} nodes`;

const list = document.getElementById("instances");
for (const instance of design.instances) {
  const item = document.createElement("li");
  item.textContent = instance.path + (instance.assembly ? ` (${instance.assembly.kind})` : "");
  list.appendChild(item);
}
