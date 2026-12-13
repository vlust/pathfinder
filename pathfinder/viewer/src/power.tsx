/** Present the build's DC readings without reconstructing circuits from
 * findings. All navigation resolves against the selected build's index. */
import type {PowerReading} from "./design.gen.ts";
import type {Index} from "./model.ts";
import {localName} from "./ui.ts";
import {ctx} from "./context.ts";

const titles: Record<string, string> = {
  bus: "Rail bus",
  contact: "Contact",
  bank: "Combined outputs",
  output: "Output",
  source: "DC supply",
  consumer: "Input",
  "bus-load": "Bus consumption",
  fuse: "Fuse",
};
const current = (ma: number) => (ma >= 1000 ? `${Number((ma / 1000).toFixed(3))} A` : `${Number(ma.toFixed(2))} mA`);
const owner = (idx: Index, id: string) => idx.ports.get(id)?.instance ?? id;
function PartLink({idx, id}: {idx: Index; id: string}) {
  const part = owner(idx, id);
  const pin = idx.ports.get(id)?.name;
  return (
    <button type="button" class="link" data-power-subject={id} title={id} onClick={() => ctx.select("instances", part)}>
      {localName(part)}
      {pin && ` · ${pin}`}
    </button>
  );
}

function Reading({idx, reading: r}: {idx: Index; reading: PowerReading}) {
  const pin = idx.ports.get(r.at)?.name;
  const title = r.kind === "bus" || r.kind === "bus-load" ? r.detail : (titles[r.kind] ?? r.kind);
  const {current_ma: draw, rating_ma: limit} = r;
  const ratio = draw != null && limit != null && limit > 0 ? draw / limit : null;
  const upstream = r.upstream.filter(id => owner(idx, id) !== owner(idx, r.at));
  const subjects = new Set(r.subjects);
  const members = (idx.design.derived.power || []).filter(
    other => other.kind === (r.kind === "bus" ? "bus-load" : "consumer") && subjects.has(other.at) && other.at !== r.at,
  );
  const showMembers = members.length > 0 && r.kind !== "consumer" && r.kind !== "bus-load";
  const estimated = r.estimated_ma > 0;
  return (
    <section class="power-reading" data-power-kind={r.kind} aria-label={title}>
      <div class="power-line">
        <strong>
          {title}
          {pin && ` · ${pin}`}
        </strong>
        <span>
          {draw == null ? "Unknown" : current(draw)}
          {limit != null && ` / ${current(limit)}`}
        </span>
      </div>
      {ratio != null && (
        <div class="power-util">
          <div class="power-track" aria-hidden="true">
            <div style={{width: `${Math.min(100, ratio * 100)}%`}} />
          </div>
          <span>{ratio > 0 && ratio < 0.01 ? "<1" : Number((ratio * 100).toFixed(1))}%</span>
        </div>
      )}
      {(estimated || r.issues.length > 0) && draw != null && (
        <div class="power-note">
          {[
            estimated ? "Estimated" : "",
            r.unresolved_ma
              ? `${current(r.unresolved_ma)} on unconfirmed paths`
              : r.issues.length
                ? "Partial total"
                : "",
          ]
            .filter(Boolean)
            .join(" · ")}
        </div>
      )}
      {r.detail && !["bus", "bus-load"].includes(r.kind) && <div class="power-note">{r.detail}</div>}
      {upstream.length > 0 && (
        <div class="power-route">
          <span>Fed by</span>
          {upstream.map((id, i) => (
            <span key={id}>
              {i > 0 && " ← "}
              <PartLink idx={idx} id={id} />
            </span>
          ))}
        </div>
      )}
      {showMembers && (
        <div class="power-members">
          <div>
            {r.kind === "bus" ? "Terminals" : "Loads"} · {members.length}
          </div>
          {members.map(m => (
            <div key={m.at} class="power-line">
              <PartLink idx={idx} id={m.at} />
              <span>{m.current_ma == null ? "Unknown" : (m.estimated_ma > 0 ? "≈ " : "") + current(m.current_ma)}</span>
            </div>
          ))}
        </div>
      )}
      {r.issues.map(issue => (
        <div class="power-note" key={issue}>
          {issue}
        </div>
      ))}
    </section>
  );
}

export function powerTab(idx: Index, path: string) {
  const readings = idx.design.derived.power?.filter(r => owner(idx, r.at) === path);
  return readings?.length
    ? {
        id: "Power",
        name: "Power",
        fill: () => (
          <div class="power-readings">
            {readings.map(r => (
              <Reading idx={idx} key={r.kind + r.at} reading={r} />
            ))}
          </div>
        ),
      }
    : undefined;
}
