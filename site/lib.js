/* What every figure on the page shares: the code renderer and the drawings.
   The stand is one drawing with states, so each section shows the same
   picture and changes only what it is about. */
(() => {
  const esc = s => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

  /* ── Code ───────────────────────────────────────────────────────────
     A line is a string, or [string, {ref, cls, diag: [severity, text]}].
     Inside a line, [[e:…]] and [[f:…]] colour a span by its domain, [[x:…]]
     and [[w:…]] underline it as an error or a warning, [[h:…]] plates it. */
  const TOKEN = /(#.*$|\/\/ .*$)|("(?:[^"\\]|\\.)*")|\b([A-Za-z_][A-Za-z0-9_]*)(?=\()/g;
  function tokens(s) {
    let out = "", i = 0, m;
    TOKEN.lastIndex = 0;
    while ((m = TOKEN.exec(s))) {
      out += esc(s.slice(i, m.index)) + `<span class="tk-${m[1] ? "c" : m[2] ? "s" : "f"}">${esc(m[0])}</span>`;
      i = TOKEN.lastIndex;
    }
    return out + esc(s.slice(i));
  }
  function line(src) {
    let out = "", i = 0, m;
    const mark = /\[\[([a-z]):(.*?)\]\]/g;
    while ((m = mark.exec(src))) {
      out += tokens(src.slice(i, m.index)) + `<span class="mk-${m[1]}">${tokens(m[2])}</span>`;
      i = mark.lastIndex;
    }
    return out + tokens(src.slice(i));
  }
  function code(el, lines, start) {
    el.innerHTML = lines.map(l => {
      const [t, o] = Array.isArray(l) ? l : [l, {}];
      const ref = o.ref ? ` data-ref="${o.ref}"` : "";
      const diag = o.diag ? `<span class="diag ${o.diag[0]}">${esc(o.diag[1])}</span>` : "";
      return `<span class="ln ${o.cls || ""}"${ref}>${line(t) || " "}</span>${diag}`;
    }).join("");
    el.style.counterReset = start ? `ln ${start - 1}` : "";
  }

  /* ── Symbols ────────────────────────────────────────────────────── */
  const bowtie = (x, y, w = 14, h = 9, cls = "") =>
    `<path class="sf ${cls}" d="M${x - w} ${y - h}L${x + w} ${y + h}V${y - h}L${x - w} ${y + h}Z"/>`;
  const coil = (x, y, cls = "") =>
    `<path class="s" d="M${x} ${y}V${y + 18}"/><rect class="sf ${cls}" x="${x - 12}" y="${y + 18}" width="24" height="16"/><path class="s" d="M${x - 6} ${y + 30}L${x + 6} ${y + 22}"/>`;
  const ticks = (x, y, w, h, n = 9) =>
    `<path class="tick" d="M${x} ${y + n}V${y}H${x + n}M${x + w - n} ${y}H${x + w}V${y + n}M${x + w} ${y + h - n}V${y + h}H${x + w - n}M${x + n} ${y + h}H${x}V${y + h - n}"/>`;

  /* ── The stand ──────────────────────────────────────────────────────
     GN2 -> PR-100 -> FV-201 -> TK-100 -> VV-202 -> VENT on top, and under
     it what drives the two valves: CAB-1, the harness W-FIELD-1, JB-1 and a
     field cable to each coil. States are attributes on the <svg>:
       data-trace          the fill circuit, followed from K4 to the coil
       data-lens           fluidic | electrical: the other domain recedes
       data-asm            cab | harness | bom: the assembly in question
       data-purge          none | open | wired | added: a third valve
       data-break          the cabinet and the harness no longer agree
       data-flow           gas moves through FV-201 */
  function stand(o = {}) {
    const D = i => (o.draw ? ` style="--d:${(i * 0.14).toFixed(2)}s"` : "");
    const fl = (d, i) => `<path class="fl d" pathLength="1" d="${d}"${D(i)}/>`;
    const tag = (x, y, t, cls = "") => `<text class="${cls}" x="${x}" y="${y}" text-anchor="middle">${t}</text>`;
    const cards = [96, 110, 124, 138, 152].map((x, i) =>
      `<rect class="sf${i === 2 ? " k4" : ""}" x="${x}" y="334" width="12" height="36"/>`).join("");
    const attrs = Object.entries(o.state || {}).map(([k, v]) => ` data-${k}="${v}"`).join("");
    return `<svg class="stand${o.draw ? " draw" : ""}" viewBox="${o.viewBox || "0 0 1000 420"}" role="img" aria-label="${esc(o.label || "The stand: a gas line with two solenoid valves and a tank, and the cabinet, harness and junction box that drive the valves.")}"${attrs}>
<g class="base">
  <g class="g-fl">
    ${fl("M72 110H196", 0)}${fl("M224 110H366", 2)}${fl("M394 110H580", 4)}${fl("M630 110H766", 6)}${fl("M794 110H902", 8)}
    <g class="f"${D(0)}><path class="sf" d="M48 134V104Q48 92 60 92Q72 92 72 104V134Z"/><path class="s" d="M60 92V85M54 85H66"/>${tag(60, 72, "GN2")}</g>
    <g class="f"${D(1)}>${bowtie(210, 110)}<path class="s" d="M210 110V98"/><path class="sf" d="M200 98A10 10 0 0 1 220 98Z"/>${tag(210, 72, "PR-100")}</g>
    <g class="f"${D(3)}>${bowtie(380, 110)}${tag(380, 72, "FV-201", "t-b")}</g>
    <g class="f"${D(5)}><rect class="sf" x="580" y="62" width="50" height="96" rx="25"/>${tag(605, 114, "TK-100")}</g>
    <g class="f"${D(7)}>${bowtie(780, 110)}${tag(780, 72, "VV-202")}</g>
    <g class="f"${D(9)}><path class="s" d="M924 98L904 110L924 122"/>${tag(914, 72, "VENT")}</g>
    <g class="f"${D(9)}>${tag(134, 127, "L-001", "t-s")}${tag(295, 127, "L-003", "t-s")}${tag(487, 127, "L-004", "t-s")}${tag(698, 127, "L-005", "t-s")}${tag(848, 127, "L-006", "t-s")}</g>
  </g>
  <g class="g-el">
    <g class="asm cab">
      <rect class="box f" x="50" y="280" width="200" height="120"${D(10)}/>${ticks(50, 280, 200, 120)}
      <g class="f"${D(10)}><text class="t-b" x="62" y="302">CAB-1</text><text class="t-s" x="62" y="317">control cabinet</text>
        <rect class="sf" x="66" y="334" width="28" height="36"/>${cards}<text class="t-s" x="130" y="329" text-anchor="middle">K4</text>
        <rect class="sf mate" x="244" y="322" width="12" height="16"/></g>
    </g>
    <g class="asm harness">
      <rect class="box" x="262" y="296" width="172" height="68" fill="none" style="fill:none;stroke:none"/>
      <g class="f"${D(12)}><path class="el" d="M268 326H428M268 330H428M268 334H428"/>
        <rect class="sf mate" x="256" y="322" width="12" height="16"/><rect class="sf" x="428" y="322" width="12" height="16"/>
        <text class="t-b" x="348" y="312" text-anchor="middle">W-FIELD-1</text><text class="t-s" x="348" y="354" text-anchor="middle">harness · 5.5 m</text></g>
      <path class="mate-x" d="M250 302l12 12M250 314l12 -12"/>
    </g>
    <g class="asm jb">
      <rect class="box f" x="440" y="300" width="200" height="64"${D(13)}/>${ticks(440, 300, 200, 64)}
      <g class="f"${D(13)}><text class="t-b" x="492" y="336">JB-1</text><text class="t-s" x="492" y="351">junction box</text>
        <rect class="sf" x="466" y="296" width="8" height="8"/><rect class="sf" x="621" y="296" width="8" height="8"/></g>
    </g>
    <g class="field">
      <g class="f"${D(3)}>${coil(380, 110)}</g><g class="f"${D(7)}>${coil(780, 110)}</g>
      <path class="el d" pathLength="1" d="M380 144V232H470V296"${D(14)}/><path class="el d" pathLength="1" d="M780 144V276H625V296"${D(15)}/>
      <g class="f"${D(15)}><text class="t-s t-el" x="388" y="196">W103</text><text class="t-s t-el" x="788" y="196">W104</text></g>
    </g>
  </g>
</g>
<g class="purge">
  <g class="g-fl"><path class="fl" d="M605 158V190H686M714 190H742"/>${bowtie(700, 190)}<path class="s" d="M760 180L744 190L760 200"/>
    ${tag(700, 174, "PV-203", "t-b")}${tag(648, 205, "L-007", "t-s")}</g>
  <g class="g-el">${coil(700, 190, "purge-pin")}
    <g class="purge-el"><path class="el" d="M700 224V250H590V296"/><rect class="sf" x="586" y="296" width="8" height="8"/><text class="t-s t-el" x="708" y="244">W107</text></g></g>
</g>
<path class="flow" d="M224 110H366M394 110H580"/>
<path class="trace" d="M130 370V386H226V330H470V232H380V146"/>
${o.hit ? `<rect class="asm-hit" data-asm="cab" x="50" y="280" width="200" height="120"/><rect class="asm-hit" data-asm="harness" x="256" y="296" width="184" height="68"/>` : ""}
</svg>`;
  }

  /* ── One part, close up ─────────────────────────────────────────────
     FV-201 with its two ports and its two pins. Every piece carries the
     names of the code lines it comes from in data-ref. */
  function part() {
    return `<svg viewBox="0 0 520 400" role="img" aria-label="FV-201: ports a and b on the gas line, pins A1 and A2 on the coil.">
<g data-ref="part"><rect class="box" x="150" y="70" width="220" height="250"/>${ticks(150, 70, 220, 250, 12)}
  <text class="t-b" x="164" y="94">FV-201</text><text class="t-s" x="164" y="110">NormallyClosedSolenoid</text></g>
<g class="g-fl">
  <g data-ref="l003 a"><path class="fl" d="M10 170H146"/><text class="t-s t-fl" x="60" y="160" text-anchor="middle">L-003</text></g>
  <g data-ref="a"><path class="fl" d="M150 170H226"/><rect class="dot-fl" x="145" y="165" width="10" height="10"/><text class="t-fl t-b" x="164" y="160">a</text></g>
  <g data-ref="b"><path class="fl" d="M294 170H370"/><rect class="dot-fl" x="365" y="165" width="10" height="10"/><text class="t-fl t-b" x="356" y="160" text-anchor="end">b</text></g>
  <g data-ref="l004 b"><path class="fl" d="M374 170H510"/><text class="t-s t-fl" x="450" y="160" text-anchor="middle">L-004</text></g>
  <g data-ref="part">${bowtie(260, 170, 34, 22)}</g>
</g>
<g class="g-el">
  <g data-ref="part"><path class="s" d="M260 170V214"/><rect class="sf" x="236" y="214" width="48" height="34"/><path class="s" d="M246 240L274 222"/></g>
  <g data-ref="A1"><path class="el" d="M246 248V320"/><rect class="dot-el" x="241" y="315" width="10" height="10"/><text class="t-el t-b" x="236" y="300" text-anchor="end">A1</text></g>
  <g data-ref="A2"><path class="el" d="M274 248V320"/><rect class="dot-el" x="269" y="315" width="10" height="10"/><text class="t-el t-b" x="284" y="300">A2</text></g>
  <g data-ref="A1 fill"><path class="el" d="M246 324V392"/><text class="t-s t-el" x="236" y="372" text-anchor="end">fill.out</text></g>
  <g data-ref="A2 fill"><path class="el" d="M274 324V392"/><text class="t-s t-el" x="284" y="372">fill.ret</text></g>
</g>
</svg>`;
  }

  /* ── The panel pf-cabinet solved for CAB-1 ──────────────────────────
     Drawn from the build's own numbers (data.js), in millimetres. A wire is
     led from its part into the duct between the rails and out again. */
  const cab = window.PF_DATA.cab;
  const byId = Object.fromEntries(cab.parts.map(p => [p.id, p]));
  const partOf = port => port.split(":")[0];
  const lands = {};
  cab.wires.forEach(w => [w.a, w.b].forEach(p => {
    const id = partOf(p);
    (lands[id] = lands[id] || []).includes(p) || lands[id].push(p);
  }));
  /* Where on its part a port is: spread along a wide part, centred on a narrow one. */
  function landing(port) {
    const p = byId[partOf(port)];
    if (!p) return null;
    const all = lands[p.id], i = all.indexOf(port);
    const x = p.w > 8 ? p.x - p.w / 2 + ((i + 1) * p.w) / (all.length + 1) : p.x;
    return { x, y: p.y < 200 ? p.y + p.h / 2 : p.y - p.h / 2 };
  }
  function wirePath(w, lane = 0) {
    const a = landing(w.a), b = landing(w.b);
    if (!a || !b) return "";
    const y = 166 + (lane % 8) * 3.6;
    return `M${a.x.toFixed(1)} ${a.y}V${y}H${b.x.toFixed(1)}V${b.y}`;
  }
  function panel(o = {}) {
    const on = new Set(o.on || []);
    /* A terminal is 5 mm wide: name the ones in question and a few to count from. */
    const named = new Set(["X1.1", "X1.5", "X1.10", "X1.PE", "X1.F1", "X1.N1", "X1.N5"]);
    const label = p => (p.w > 8 || named.has(p.id) || on.has(p.id) ? p.id.replace("X1.", "") : "");
    const parts = cab.parts.filter(p => p.id !== "X1.J").map(p => {
      const hot = on.has(p.id) ? " on" : "";
      const ty = p.y < 200 ? p.y - p.h / 2 - 3 : p.y + p.h / 2 + 7;
      return `<rect class="part${hot}" x="${p.x - p.w / 2}" y="${p.y - p.h / 2}" width="${p.w}" height="${p.h}"/>` +
        `<text class="${hot}" x="${p.x}" y="${ty}" text-anchor="middle">${label(p)}</text>`;
    }).join("");
    return `<svg class="panel" viewBox="18 22 240 286" role="img" aria-label="${esc(o.label || "The panel of CAB-1 as pf-cabinet derived it: two rails, three ducts, every part at its position.")}">
${cab.ducts.map(d => `<rect class="duct" x="${d.x1}" y="${d.y - d.w / 2}" width="${d.x2 - d.x1}" height="${d.w}"/>`).join("")}
${cab.rails.map(r => `<rect class="rail hair" x="${r.x}" y="${r.y - r.h / 2}" width="${r.len}" height="${r.h}"/>`).join("")}
${cab.ends.map(e => `<rect class="end" x="${e.x - e.w / 2}" y="${e.y - e.h / 2}" width="${e.w}" height="${e.h}"/>`).join("")}
${parts}
<text class="dim-t" x="22" y="34">duct</text><text class="dim-t" x="22" y="176">duct</text><text class="dim-t" x="22" y="302">duct</text>
${o.inner || ""}
</svg>`;
  }

  /* ── The formboard of W-FIELD-1, from the build ─────────────────── */
  function formboard() {
    /* The board's own coordinates, pulled together: its trunk is 4.2 m. */
    const fx = { 0: 60, 90: 104, 240: 176, 430: 260, 660: 344, 900: 452 }, fy = y => 14 + y * 0.62;
    const fb = window.PF_DATA.formboard, n = Object.fromEntries(fb.nodes.map(x => [x.id, { x: fx[x.x], y: fy(x.y) }]));
    const ours = new Set(["S2", "TRUNK", "S5"]);
    const segs = fb.segs.map(s => {
      const a = n[s.a], b = n[s.b], mx = (a.x + b.x) / 2, my = (a.y + b.y) / 2;
      const text = s.id === "TRUNK" ? "trunk · 4200" : s.len;
      return `<path class="${ours.has(s.id) ? "trace" : "el"}" style="stroke-width:${1 + s.n * 0.3}" d="M${a.x} ${a.y}L${b.x} ${b.y}"/>` +
        `<text class="t-s" x="${mx}" y="${my - 8}" text-anchor="middle">${text}</text>`;
    }).join("");
    const plug = id => `<rect class="sf" x="${n[id].x - 34}" y="${n[id].y - 12}" width="34" height="24"/><text class="t-b" x="${n[id].x - 17}" y="${n[id].y + 4}" text-anchor="middle">${id}</text>`;
    const lead = id => `<path class="el" d="M${n[id].x} ${n[id].y}l20 -7M${n[id].x} ${n[id].y}l22 0M${n[id].x} ${n[id].y}l20 7"/><text class="t-b" x="${n[id].x + 28}" y="${n[id].y + 4}">${id}</text>`;
    return `<svg viewBox="0 0 520 270" role="img" aria-label="The formboard of the harness W-FIELD-1: three plugs, a trunk, three cable ends.">
${segs}${["X1", "X2", "X3"].map(plug).join("")}${["W1", "W2", "W3"].map(lead).join("")}
<rect class="sf" x="${n.B1.x - 5}" y="${n.B1.y - 5}" width="10" height="10"/><rect class="sf" x="${n.B2.x - 5}" y="${n.B2.y - 5}" width="10" height="10"/>
<text class="t-s" x="26" y="262">to CAB-1</text><text class="t-s" x="494" y="262" text-anchor="end">to JB-1 · lengths in mm</text>
</svg>`;
  }

  window.PF = { esc, code, line, stand, part, panel, formboard, wirePath, cab, bowtie, coil, ticks };
})();
