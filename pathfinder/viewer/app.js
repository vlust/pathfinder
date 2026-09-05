"use strict";

const design = JSON.parse(document.getElementById("design").textContent);
document.title = `${design.root} — Pathfinder`;
document.getElementById("summary").textContent =
  `${design.root}: ${design.instances.length} instances, ${design.ports.length} ports, ` +
  `${design.nets.length} nets, ${design.segments.length} segments, ${design.nodes.length} nodes`;

const list = document.getElementById("instances");
const components = document.getElementById("components");
const portsByInstance = new Map();
for (const port of design.ports) {
  if (!portsByInstance.has(port.instance)) portsByInstance.set(port.instance, []);
  portsByInstance.get(port.instance).push(port);
}

for (const instance of design.instances) {
  const item = document.createElement("li");
  item.textContent = instance.path + (instance.assembly ? ` (${instance.assembly.kind})` : "");
  list.appendChild(item);

  if (instance.kind !== "component") continue;
  const box = document.createElement("article");
  box.className = "component";
  const header = document.createElement("header");
  const title = document.createElement("h2");
  title.textContent = instance.path.split("/").at(-1);
  header.appendChild(title);
  const path = document.createElement("p");
  path.className = "instance-path";
  path.textContent = instance.path;
  header.appendChild(path);
  const description = [instance.part?.manufacturer, instance.part?.mpn].filter(Boolean).join(" · ");
  if (description) {
    const part = document.createElement("p");
    part.textContent = description;
    header.appendChild(part);
  }
  box.appendChild(header);
  const ports = document.createElement("ul");
  ports.className = "ports";
  for (const port of portsByInstance.get(instance.path) || []) {
    const row = document.createElement("li");
    // Domain values come from the IR enum; authored names are only text.
    row.className = `port ${port.domain}`;
    row.title = `${port.id}\nNet: ${port.net}`;
    const name = document.createElement("span");
    name.className = "port-name";
    name.textContent = port.name;
    const domain = document.createElement("span");
    domain.className = "domain";
    domain.textContent = port.domain;
    row.appendChild(name);
    row.appendChild(domain);
    ports.appendChild(row);
  }
  box.appendChild(ports);
  components.appendChild(box);
}
