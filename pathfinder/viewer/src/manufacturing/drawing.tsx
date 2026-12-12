import {useLayoutEffect, useMemo, useRef, useState} from "preact/hooks";
import type {ComponentChildren} from "preact";
import {Icon} from "../pictures.tsx";
import type {Bench} from "../bench.ts";
import type {PhysicalContext} from "../context.ts";
import {drawPhysical} from "../inspector.ts";
import * as Loom from "../loom.ts";
import * as PF from "../model.ts";
import * as Panel from "../panel.ts";
import type {Group, Row} from "./work.ts";

interface DrawingProps {
  children: ComponentChildren;
  one: Bench;
  group: Group;
  active: Row;
  pick: (matches: (r: Row) => boolean) => void;
  checked: Record<string, string>;
}

const pinName = (name: string) => name.replace(/^(back|face)\./, "");
const portIds = (idx: PF.Index, id?: string) => {
  const conductor = id && idx.conductors.get(id);
  return conductor ? [...conductor.a.lands, ...conductor.b.lands] : [];
};

function partAnchor(sheet: SVGSVGElement, instance: string) {
  const path = CSS.escape(instance);
  return sheet.querySelector(`[data-placed="${path}"] .panel-part, [data-on-face="${path}"]`);
}

function placementAnchor(sheet: SVGSVGElement, row: Row) {
  if (row.mounting) return sheet.querySelector(".selected > :is(.panel-rail,.panel-duct,.panel-item)");
  if (row.instance) {
    const part = partAnchor(sheet, row.instance);
    if (part) return part;
  }
  return row.enclosure ? sheet.querySelector(".panel-plate:not(.face-plate)") : null;
}

// Include the full route, even when it takes the long way around a duct.
// Use the authored part positions for wires without a drawn route.
function followWire(sheet: SVGSVGElement, full: string) {
  sheet.setAttribute("viewBox", full);
  const items = [...sheet.querySelectorAll(".panel-part.highlight, [data-wire]")];
  const transform = sheet.getScreenCTM()?.inverse();
  if (!transform || !items.length) return;
  const bounds = items.map(item => item.getBoundingClientRect());
  const a = new DOMPoint(Math.min(...bounds.map(r => r.left)), Math.min(...bounds.map(r => r.top))).matrixTransform(
    transform,
  );
  const b = new DOMPoint(Math.max(...bounds.map(r => r.right)), Math.max(...bounds.map(r => r.bottom))).matrixTransform(
    transform,
  );
  const box = sheet.viewBox.baseVal;
  const pad = Math.max(box.width, box.height) * 0.09;
  box.x = a.x - pad;
  box.y = a.y - pad;
  box.width = b.x - a.x + 2 * pad;
  box.height = b.y - a.y + 2 * pad;
}

// Pan and zoom the sheet itself. Taking control manually leaves the view
// where the technician put it until they explicitly resume following.
export function Drawing({one, group, active, pick, checked, children}: DrawingProps) {
  const idx = useMemo(() => PF.index(one.drawing), [one]);
  const scope = one.assembly;
  const loom = useMemo(() => PF.loom(idx, scope), [idx, scope]);
  const face = useRef<SVGSVGElement>(null);
  const canvas = useRef<SVGSVGElement>(null);
  const full = useRef("");
  const labels = useRef<HTMLDivElement>(null);
  const positionLabels = useRef(() => {});
  const [follow, setFollow] = useState(true);
  const [enlarged, setEnlarged] = useState(false);
  const [side, setSide] = useState("wire-entry");
  const path = active.instance;
  const views = path && active.cavity ? PF.views(idx, path).filter((v): v is PF.ViewDef => !v.missing) : [];
  const chosen = views.find(v => v.id.endsWith(side)) ?? views[0];
  const layout = one.layout;
  const wire = layout && active.connection && idx.conductors.get(active.connection);
  const labelText = active.landings ?? (layout && !active.blocked ? [active.cells[0]] : []);
  const hasSheet = !!layout || !!loom?.points.length;
  const matchPin = (id: string) => {
    const port = idx.ports.get(id);
    return (r: Row) =>
      r.cavity
        ? !!port && r.instance === port.instance && pinName(port.name) === r.cavity
        : portIds(idx, r.connection).includes(id);
  };
  // The viewer sets this when it scales the canvas. Here zoom comes
  // from the SVG viewBox, including the initial fit and window resizes.
  function syncViewport() {
    const sheet = canvas.current;
    const scale = sheet?.getScreenCTM()?.a;
    if (sheet && scale) sheet.style.setProperty("--sheet-zoom", String(scale));
    positionLabels.current();
  }
  useLayoutEffect(() => {
    const sheet = canvas.current!;
    const connections = new Set(active.connection ? [active.connection] : path ? idx.cables.get(path) : []);
    const ports = new Set([...connections].flatMap(id => portIds(idx, id)));
    if (path && active.cavity)
      for (const port of idx.instancePorts.get(path) ?? []) if (matchPin(port.id)(active)) ports.add(port.id);
    const select = (kind: string, id: string) =>
      pick(r => {
        if (kind === "connections") return r.connection === id;
        if (r.instance && (PF.within(r.instance, id) || PF.within(id, r.instance))) return true;
        return !r.cavity && portIds(idx, r.connection).some(p => idx.ports.get(p)?.instance === id);
      });
    const ctx: PhysicalContext = {
      scope,
      current: idx,
      old: null,
      snapshotFor: () => idx,
      domains: new Set(["electrical"]),
      selected: active.mounting
        ? {kind: "mounting", id: active.mounting}
        : active.connection
          ? {kind: "connections", id: active.connection}
          : {kind: "instances", id: path},
      highlight: {snapshot: "current", connections, ports},
      mark: () => "",
      selects: id => !!path && PF.within(path, id),
      pick: select,
      select,
      pickPort: id => pick(matchPin(id)),
      selectAspect: s => {
        if (s.kind === "mounting") pick(r => r.mounting === s.id || r.instance === s.id);
      },
      selectSection: (_, id) => {
        const ids = loom?.sections.find(s => s.id === id)?.conductors.map(c => c.id) ?? [];
        pick(r => !!r.connection && ids.includes(r.connection));
      },
      setLayout() {},
      finish() {},
    };
    if (layout)
      Panel.render(ctx, 0, {
        idx,
        provider: "panel",
        arranged: {...layout, assembly: scope},
        availability: "ready",
        label: "Panel",
        provenance: "",
      });
    else if (loom)
      Loom.render(ctx, 0, {
        idx,
        provider: "loom",
        loom,
        availability: "ready",
        label: "Harness",
        provenance: "",
        unplaced: [],
      });
    if (hasSheet && !full.current) {
      const {x, y, width, height} = sheet.getBBox();
      const pad = Math.max(width, height) * 0.04;
      full.current = [x - pad, y - pad, width + pad * 2, height + pad * 2].join(" ");
      sheet.setAttribute("viewBox", full.current);
    }
    // Place readable endpoint names in screen pixels. A wire between
    // different faces may have no route at all. Never draw a guessed path.
    if (layout && follow) {
      if (wire) followWire(sheet, full.current);
      else sheet.setAttribute("viewBox", full.current);
    }
    if (labels.current) {
      const anchors = wire
        ? [wire.a, wire.b].map(end => {
            const id = end.lands[0];
            if (!id) return null;
            const instance = idx.ports.get(id)?.instance;
            return (
              (instance && partAnchor(sheet, instance)) || sheet.querySelector(`[data-port-id="${CSS.escape(id)}"]`)
            );
          })
        : [placementAnchor(sheet, active)];
      const names = labels.current;
      positionLabels.current = () => {
        const bounds = sheet.getBoundingClientRect();
        // Position labels by the physical locations of the terminals,
        // independent of their order in the wire table.
        const boxes = anchors.map(anchor => anchor?.getBoundingClientRect());
        const upper = (boxes[0]?.top ?? 0) <= (boxes[1]?.top ?? 0) ? 0 : 1;
        boxes.forEach((box, i) => {
          const label = names.children[i] as HTMLElement;
          label.hidden =
            !box ||
            box.right < bounds.left ||
            box.left > bounds.right ||
            box.bottom < bounds.top ||
            box.top > bounds.bottom;
          if (!box || label.hidden) return;
          label.style.left = `${Math.max(0, Math.min(bounds.width - label.offsetWidth, box.left - bounds.left + (box.width - label.offsetWidth) / 2))}px`;
          const above = box.top - bounds.top - label.offsetHeight - 6,
            below = box.bottom - bounds.top + 6;
          const limit = bounds.height - label.offsetHeight;
          const y = (i === upper && above >= 0) || below > limit ? above : below;
          label.style.top = `${Math.max(0, Math.min(limit, y))}px`;
        });
        if (anchors.length < 2) return;
        // Both components may be against the same edge after a pan.
        const a = names.children[upper] as HTMLElement;
        const b = names.children[1 - upper] as HTMLElement;
        if (a.hidden || b.hidden) return;
        const first = a.getBoundingClientRect(),
          second = b.getBoundingClientRect();
        if (
          first.right <= second.left ||
          second.right <= first.left ||
          first.bottom <= second.top ||
          second.bottom <= first.top
        )
          return;
        const top = Math.max(0, Math.min(first.top - bounds.top, bounds.height - first.height - second.height - 3));
        a.style.top = `${top}px`;
        b.style.top = `${top + first.height + 3}px`;
      };
    }
    const detail = face.current;
    if (detail && chosen && path) {
      detail.replaceChildren();
      drawPhysical(ctx, detail, chosen, path, {onPort: port => pick(matchPin(port.id))});
      for (const pin of detail.querySelectorAll<SVGElement>("[data-port-id]")) {
        const rows = group.rows.filter(matchPin(pin.dataset.portId!));
        if (rows.length && rows.every(r => r.id && checked[r.id])) pin.classList.add("done");
      }
    }
    const observer = new ResizeObserver(syncViewport);
    observer.observe(sheet);
    syncViewport();
    return () => {
      observer.disconnect();
      positionLabels.current = () => {};
    };
  }, [active, checked, side, follow]);
  const drag = useRef<{x: number; y: number} | null>(null);
  function zoom(scale: number, clientX?: number, clientY?: number) {
    setFollow(false);
    const sheet = canvas.current!;
    const box = sheet.viewBox.baseVal;
    const point =
      clientX == null
        ? {x: box.x + box.width / 2, y: box.y + box.height / 2}
        : new DOMPoint(clientX, clientY).matrixTransform(sheet.getScreenCTM()!.inverse());
    const width = Number(full.current.split(" ")[2]);
    scale = Math.min(width / box.width, Math.max(scale, width / box.width / 20));
    box.x += (point.x - box.x) * (1 - scale);
    box.y += (point.y - box.y) * (1 - scale);
    box.width *= scale;
    box.height *= scale;
    syncViewport();
  }
  return (
    <>
      <header class="toolbar">
        {children}
        {hasSheet && !(enlarged && active.cavity && chosen) && (
          <div class="tools zoom">
            {layout && active.connection && (
              <button class="side-choice" type="button" aria-pressed={follow} onClick={() => setFollow(!follow)}>
                Follow wire
              </button>
            )}
            <Icon name="zoomOut" label="Zoom out" onClick={() => zoom(1.4)} />
            <Icon name="zoomIn" label="Zoom in" onClick={() => zoom(1 / 1.4)} />
            <Icon
              name="fit"
              label="Fit"
              onClick={() => {
                setFollow(false);
                canvas.current!.setAttribute("viewBox", full.current);
                syncViewport();
              }}
            />
          </div>
        )}
      </header>
      <div class="sheet" hidden={!hasSheet || (enlarged && !!active.cavity && !!chosen)}>
        {labelText.length > 0 && (!active.landings || wire) && (
          <div class="landings" ref={labels}>
            {labelText.map((name, i) => (
              <span key={i}>{name}</span>
            ))}
          </div>
        )}
        <svg
          ref={canvas}
          id="canvas"
          onWheel={e => {
            e.preventDefault();
            zoom(e.deltaY > 0 ? 1.15 : 1 / 1.15, e.clientX, e.clientY);
          }}
          onPointerDown={e => {
            drag.current = {x: e.clientX, y: e.clientY};
          }}
          onPointerMove={e => {
            const last = drag.current;
            if (!last || !e.buttons) return;
            const svg = e.currentTarget,
              box = svg.viewBox.baseVal;
            const dx = e.clientX - last.x,
              dy = e.clientY - last.y;
            if (!svg.hasPointerCapture(e.pointerId) && Math.hypot(dx, dy) < 4) return;
            setFollow(false);
            svg.setPointerCapture(e.pointerId);
            const scale = svg.getScreenCTM()!.a;
            box.x -= dx / scale;
            box.y -= dy / scale;
            positionLabels.current();
            drag.current = {x: e.clientX, y: e.clientY};
          }}
          onPointerUp={() => {
            drag.current = null;
          }}
        />
      </div>
      {!hasSheet && <p class="missing">{one.kind === "cabinet" ? "Panel layout missing" : "No formboard supplied"}</p>}
      {active.cavity && (
        <div class={enlarged && chosen && hasSheet ? "face enlarged" : "face"}>
          <div class="caption">
            {views.length > 1 ? (
              <fieldset aria-label="Connector side">
                {views.map(v => (
                  <button
                    type="button"
                    class="side-choice"
                    key={v.id}
                    aria-pressed={chosen === v}
                    onClick={() => setSide(v.id.split(".").at(-1)!)}
                  >
                    {v.label || v.id}
                  </button>
                ))}
              </fieldset>
            ) : (
              chosen?.label || "Physical view unavailable"
            )}
            {chosen && hasSheet && (
              <Icon
                name={enlarged ? "shrink" : "fullscreen"}
                label={enlarged ? "Show layout" : "Enlarge"}
                onClick={() => setEnlarged(!enlarged)}
              />
            )}
          </div>
          {chosen ? (
            <svg
              ref={face}
              id="face"
              aria-label={chosen.label}
              viewBox={`-2 -2 ${chosen.width + 4} ${chosen.height + 4}`}
            />
          ) : (
            <div class="pins">
              {group.rows.map((r, i) => (
                <button type="button" key={i} aria-pressed={r === active} onClick={() => pick(row => r === row)}>
                  {r.cavity} {r.id && checked[r.id] ? "✓" : ""}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </>
  );
}
