"use strict";

function render(design) {
  document.title = `${design.root} — Pathfinder`;
  document.getElementById("summary").textContent =
    `${design.root}: ${design.instances.length} instances, ${design.ports.length} ports, ` +
    `${design.nets.length} nets, ${design.segments.length} segments, ${design.nodes.length} nodes`;

  const list = document.getElementById("instances");
  const components = document.getElementById("components");
  list.replaceChildren();
  components.replaceChildren();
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

}

render(JSON.parse(document.getElementById("design").textContent));

// A file opened from disk stays fully self-contained. HTTP watch previews fetch
// only a sibling artifact; failed edits leave the previous valid graph visible.
if (location.protocol === "http:" || location.protocol === "https:") {
  let previous = JSON.stringify(JSON.parse(document.getElementById("design").textContent));
  async function poll() {
    try {
      const response = await fetch(new URL("design.json", location.href), {cache: "no-store"});
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const design = await response.json();
      const current = JSON.stringify(design);
      if (current !== previous) {
        render(design);
        previous = current;
      }
    } catch (error) {
      // Keep the last successful rendering through rebuilds or a stopped server.
    } finally {
      setTimeout(poll, 1000);
    }
  }
  setTimeout(poll, 1000);
}
