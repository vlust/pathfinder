/* The page: one block per section, in reading order. Every figure follows the
   same valve, FV-201, and most of them show the same stand in another state. */
(() => {
  const { esc, code, stand, part, panel, formboard, wirePath, cab } = window.PF;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const pad2 = n => String(n).padStart(2, "0");

  /* One pressed button in a group; `pick` gets its dataset. */
  function group(el, pick) {
    el.addEventListener("click", e => {
      const b = e.target.closest("button");
      if (!b || !el.contains(b)) return;
      $$("button", el).forEach(x => x.setAttribute(x.hasAttribute("aria-selected") ? "aria-selected" : "aria-pressed", x === b));
      pick(b.dataset, b);
    });
  }
  /* Run `fn` the first time `el` is well inside the window. */
  function onSeen(el, fn, threshold = 0.4) {
    const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { io.disconnect(); fn(); } }), { threshold });
    io.observe(el);
  }
  const mkStand = (state, o = {}) => stand({ ...o, state: { purge: "none", ...state } });

  /* ── Chrome: theme, thread, status line ─────────────────────────── */
  const root = document.documentElement, themeBtn = $("#theme");
  // The button shows the theme it switches to, a sun or a moon, and says so.
  const showTheme = () => {
    const other = root.dataset.theme === "dark" ? "light" : "dark";
    themeBtn.title = `Switch to ${other} theme`;
    themeBtn.setAttribute("aria-label", themeBtn.title);
  };
  themeBtn.addEventListener("click", () => {
    root.dataset.theme = root.dataset.theme === "dark" ? "light" : "dark";
    try { localStorage.setItem("pf-theme", root.dataset.theme); } catch (e) { /* private window */ }
    showTheme();
  });
  showTheme();

  const steps = $$("section.step"), nodes = $("#thread-nodes"), navLinks = $$(".top-nav a");
  nodes.innerHTML = steps.map((s, i) => `<li><a href="#${s.id}">${pad2(i + 1)}</a></li>`).join("");
  let current = -2;
  function follow() {
    const mark = innerHeight * 0.5;
    let at = -1;
    steps.forEach((s, i) => { if (s.getBoundingClientRect().top < mark) at = i; });
    if (at === current) return;
    current = at;
    $$("li", nodes).forEach((li, i) => { li.classList.toggle("on", i === at); li.classList.toggle("done", i <= at); });
    navLinks.forEach((a, i) => a.classList.toggle("on", i === at));
    $("#thread-fill").style.height = at < 0 ? "0" : `${(at / (steps.length - 1)) * 100}%`;
    $("#st-section").textContent = at < 0 ? "Following" : `${pad2(at + 1)} · ${steps[at].dataset.name}`;
    $("#st-count").textContent = `${pad2(at + 1)} / ${pad2(steps.length)}`;
  }
  addEventListener("scroll", follow, { passive: true });
  addEventListener("resize", follow);
  follow();

  if (!calm && "IntersectionObserver" in window) {
    document.body.classList.add("reveal-on");
    const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add("seen"); io.unobserve(e.target); } }),
      { threshold: 0.08, rootMargin: "0px 0px -6% 0px" });
    $$(".step-head, .step .fig, .after, .loop").forEach(el => io.observe(el));
  }
  $$("#loop li").forEach((li, i) => li.style.setProperty("--i", i));

  /* ── Hero ───────────────────────────────────────────────────────── */
  $('[data-stand="hero"]').innerHTML = mkStand({ trace: "" }, { draw: !calm });

  /* ── 01 One source ──────────────────────────────────────────────── */
  code($("#part-code"), [
    'load("@hardware/process.star", "NormallyClosedSolenoid")',
    'load("//lib/interfaces.star", "DigitalOut24V")',
    "",
    ['[[f:l003 = Line("L-003")]]', { ref: "l003" }],
    ['[[f:l004 = Line("L-004")]]', { ref: "l004" }],
    ['[[e:fill = DigitalOut24V("fill")]]', { ref: "fill" }],
    "",
    ['fv = NormallyClosedSolenoid("FV-201",', { ref: "part" }],
    ["    [[f:a = l003]],", { ref: "a" }],
    ["    [[f:b = l004]],", { ref: "b" }],
    ["    [[e:A1 = fill.out]],", { ref: "A1" }],
    ["    [[e:A2 = fill.ret]],", { ref: "A2" }],
    ['    purpose = "fills the tank")', { ref: "part" }],
  ]);
  const partDraw = $("#part-draw");
  partDraw.innerHTML = part();
  {
    const lines = $$("#part-code .ln[data-ref]"), els = $$("[data-ref]", partDraw);
    let touched = false;
    const light = refs => {
      lines.forEach(l => l.classList.toggle("hot", refs.includes(l.dataset.ref)));
      els.forEach(e => e.classList.toggle("hot", e.dataset.ref.split(" ").some(r => refs.includes(r))));
      partDraw.classList.toggle("dim-others", refs.length > 0);
    };
    const wire = (el, refs) => {
      el.addEventListener("pointerenter", () => { touched = true; light(refs); });
      el.addEventListener("pointerleave", () => light([]));
    };
    lines.forEach(l => wire(l, [l.dataset.ref]));
    els.forEach(e => wire(e, e.dataset.ref.split(" ")));
    /* Shown once, so the link between the two panes is seen without a pointer. */
    onSeen($("#fig-part"), () => {
      if (calm) return;
      ["a", "b", "A1", "A2", null].forEach((r, i) => setTimeout(() => touched || light(r ? [r] : []), 600 + i * 850));
    });
    group($("#lens"), d => {
      partDraw.dataset.lens = d.lens;
      $("#fig-part").dataset.lens = d.lens;
    });
  }

  /* ── 02 Derived ─────────────────────────────────────────────────── */
  const deriveHost = $('[data-stand="derive"]');
  deriveHost.innerHTML = mkStand({ trace: "", asm: "cab" }, { hit: true });
  $("#chain").innerHTML = [
    ["cab", "K4 · out1"], ["cab", "W13"], ["cab", "X1.5"], ["cab", "X11"], ["harness", "X2", "mate"], ["harness", "W2 / 1"],
    ["jb", "JB-1 · X2.5"], ["", "W103 / 1"], ["", "FV-201 · A1"],
  ].map(([a, t, c]) => `<li${a ? ` data-in="${a}"` : ""}${c ? ` class="${c}"` : ""}><span>${t}</span></li>`).join("");
  const colour = { RD: "#ff5a4f", BU: "#5b9cf5", WH: "var(--ink)", BN: "#b07a4a", VT: "#b78cf5" };
  const chip = c => `<i class="chip" style="background:${colour[c] || "none"}"></i>${c}`;
  const w13 = cab.wires.find(w => w.id === "W13");
  const docs = {
    cab: () => `<div class="grid">${panel({ on: ["K4", "X1.5"], inner: `<path class="trace" d="${wirePath(w13)}"/>` })}</div>
      <div><h3>Panel layout and wire list</h3><p class="src">The layout sheet lists the parts rail by rail. pf-cabinet placed them, led 29 wires and measured each one.</p>
      <div class="tbl-scroll"><table><tr><th>Wire</th><th>From</th><th>To</th><th>Colour</th><th class="num">mm²</th><th class="num">Cut, mm</th></tr>
      ${cab.wires.slice(10, 16).map(w => `<tr${w.id === "W13" ? ' class="on"' : ""}><td>${w.id}</td><td>${w.a}</td><td>${w.b}</td><td>${chip(w.col)}</td><td class="num">${w.mm2}</td><td class="num">${w.len.toFixed(1)}</td></tr>`).join("")}
      <tr class="more"><td colspan="6">and 23 more, with 57 ferrules</td></tr></table></div></div>`,
    harness: () => `<div class="grid">${formboard()}</div>
      <div><h3>Formboard and cut list</h3><p class="src">The run lengths are pinned in a file beside the layout sheet, because someone laid them out on purpose. pf-harness derives the rest.</p>
      <div class="tbl-scroll"><table><tr><th>Item</th><th>What</th><th class="num">Cut, mm</th></tr>
      <tr><td>W1</td><td>Belden 9842, 2 pairs, screened</td><td class="num">5500</td></tr>
      <tr class="on"><td>W2</td><td>Actuator cable, 4 × 0.5 mm²</td><td class="num">5500</td></tr>
      <tr><td>W3</td><td>Belden 9842, 2 pairs, screened</td><td class="num">5500</td></tr>
      <tr><td>W-D3</td><td>Drain lead, GNYE</td><td class="num">200</td></tr>
      <tr><td>H1</td><td>Heat shrink, 12 mm</td><td class="num">80</td></tr>
      <tr class="more"><td colspan="3">3 plugs, 8 ferrules, 2 ring lugs, 1 splice</td></tr></table></div></div>`,
    bom: () => `<div><h3>By assembly</h3><p class="src">One bill per assembly, so each can be ordered and built on its own.</p>
      <div class="tbl-scroll"><table><tr><th>Assembly</th><th>Kind</th><th class="num">Lines</th></tr>
      <tr><td>CAB-1</td><td>control cabinet</td><td class="num">21</td></tr><tr><td>W-FIELD-1</td><td>field harness</td><td class="num">8</td></tr>
      <tr><td>JB-1</td><td>junction box</td><td class="num">6</td></tr><tr><td>STAND</td><td>process and field cables</td><td class="num">13</td></tr></table></div></div>
      <div><h3>CAB-1, some of its lines</h3><p class="src">Counted from the design. A ferrule is on the bill because a wire end needs it, not because someone remembered.</p>
      <div class="tbl-scroll"><table><tr><th class="num">Qty</th><th>Part</th><th>Maker</th></tr>
      <tr><td class="num">10</td><td>2002-1201 terminal block</td><td>WAGO</td></tr><tr><td class="num">7</td><td>2002-1204 terminal block</td><td>WAGO</td></tr>
      <tr class="on"><td class="num">1</td><td>EL2008 digital output</td><td>Beckhoff</td></tr><tr><td class="num">1</td><td>EK1100 coupler</td><td>Beckhoff</td></tr>
      <tr><td class="num">57</td><td>Ferrule 0.5 mm²</td><td>DIN 46228-4</td></tr><tr><td class="num">3</td><td>CD 40X60 duct, 1500 mm</td><td>Phoenix Contact</td></tr>
      <tr><td class="num">2</td><td>NS 35 rail, 880 mm</td><td>Phoenix Contact</td></tr></table></div></div>`,
  };
  function showAsm(a) {
    $("#asm-doc").innerHTML = docs[a]();
    $("svg", deriveHost).dataset.asm = a;
    $("#chain").dataset.asm = a;
    $$("#asm-tabs button").forEach(b => b.setAttribute("aria-selected", b.dataset.asm === a));
  }
  group($("#asm-tabs"), d => showAsm(d.asm));
  deriveHost.addEventListener("click", e => { const a = e.target.dataset.asm; if (a) showAsm(a); });
  showAsm("cab");

  /* ── 03 Full control ────────────────────────────────────────────── */
  /* The design is the same at every level: one net into two ports. What
     changes is how much the layout sheet beside it says about the wire. */
  code($("#control-design"), [
    'valve = DigitalOut24V("valve")',
    ["", { cls: "gap" }],
    'k4 = EL2008("K4",',
    "    pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)",
    'x1_5 = TopJobS_2002_1201("X1.5", p1 = valve.out,',
    "    [[h:p2 = k4.out1]])",
  ], 31);
  const levels = [
    {
      lines: [
        'Cabinet(name = "CAB-1", wiring = ControlWiring)',
        "",
        "# Nothing here about this wire. The ports are one",
        "# net, and the policy builds it.",
      ],
      spec: ["WH", "0.5 mm²"], wire: "derived", ends: ["derived", "derived"],
      rows: [["Conductor", "hook-up wire, WH, 0.5 mm²", "Wiring policy"], ["Length", "195.6 mm", "pf-cabinet"],
        ["End at K4", "ferrule 0.5 mm²", "The port"], ["End at X1.5", "ferrule 0.5 mm²", "The port"]],
    },
    {
      lines: [
        ['w13 = HookupWire("W13", [[h:k4.out1]], [[h:x1_5.p2]],', { cls: "add" }],
        ["    colour = VT, gauge = mm2(0.75))", { cls: "add" }],
        'Cabinet(name = "CAB-1", wiring = ControlWiring)',
        "",
        "# This wire is yours now. Its ends still finish",
        "# themselves.",
      ],
      spec: ["VT", "0.75 mm²"], wire: "yours", ends: ["derived", "derived"],
      rows: [["Conductor", "hook-up wire, VT, 0.75 mm²", "You"], ["Length", "195.6 mm", "pf-cabinet"],
        ["End at K4", "ferrule 0.75 mm²", "The port"], ["End at X1.5", "ferrule 0.75 mm²", "The port"]],
    },
    {
      lines: [
        'w13 = HookupWire("W13", k4.out1, [[h:Bare(x1_5.p2)]],',
        "    colour = VT, gauge = mm2(0.75))",
        'Cabinet(name = "CAB-1", wiring = ControlWiring)',
        "",
        "# No ferrule on this end. Your call, and it holds.",
      ],
      spec: ["VT", "0.75 mm²"], wire: "yours", ends: ["derived", "yours"],
      rows: [["Conductor", "hook-up wire, VT, 0.75 mm²", "You"], ["Length", "195.6 mm", "pf-cabinet"],
        ["End at K4", "ferrule 0.75 mm²", "The port"], ["End at X1.5", "bare, no ferrule", "You"]],
    },
  ];
  let lastLevel = levels[0];
  function showLevel(i) {
    const L = levels[i], stroke = colour[L.spec[0]];
    code($("#control-code"), L.lines, 14);
    const end = (x, cls) => `<rect class="sf ${cls}" x="${x}" y="52" width="22" height="16" style="stroke:${stroke}"/>`;
    $("#control-draw").innerHTML = `<svg viewBox="0 0 460 120" role="img" aria-label="The wire from K4 to X1.5.">
      <rect class="sf" x="20" y="34" width="84" height="52"/><text class="t-b" x="62" y="57" text-anchor="middle">K4</text><text class="t-s" x="62" y="72" text-anchor="middle">out1</text>
      <rect class="sf" x="356" y="34" width="84" height="52"/><text class="t-b" x="398" y="57" text-anchor="middle">X1.5</text><text class="t-s" x="398" y="72" text-anchor="middle">point 2</text>
      <path class="el ${L.wire}" style="stroke:${stroke}" d="M126 60H334"/>${end(104, L.ends[0])}${end(334, L.ends[1])}
      <text x="230" y="46" text-anchor="middle">W13 · ${L.spec.join(" · ")}</text>
      <text class="t-s" x="230" y="82" text-anchor="middle">195.6 mm</text>
      <text class="t-s" x="20" y="110">dashed: derived</text><text class="t-s" x="440" y="110" text-anchor="end">solid: stated in the layout sheet</text></svg>`;
    $("#control-table").innerHTML = `<tr><th>What</th><th>Is</th><th>Decided by</th></tr>
      <tr><td>Connection</td><td>K4 · out1 to X1.5 · 2</td><td><span class="by you">You</span></td></tr>` +
      L.rows.map((r, k) => `<tr class="${lastLevel.rows[k][2] !== r[2] ? "flip" : ""}"><td>${r[0]}</td><td>${r[1]}</td><td><span class="by ${r[2] === "You" ? "you" : "crate"}">${r[2]}</span></td></tr>`).join("");
    lastLevel = L;
  }
  group($("#level"), d => showLevel(+d.level));
  showLevel(0);

  /* ── 04 Interfaces ──────────────────────────────────────────────── */
  {
    const box = (x, t, s) => `<rect class="sf" x="${x}" y="8" width="160" height="50"/><text class="t-b" x="${x + 80}" y="30" text-anchor="middle">${t}</text><text class="t-s" x="${x + 80}" y="46" text-anchor="middle">${s}</text>`;
    const doc = (x, t, s) => `<path class="doc-ic" d="M${x} 146H${x + 92}L${x + 110} 164V214H${x}Z"/><path class="s" d="M${x + 92} 146V164H${x + 110}"/><text x="${x + 10}" y="186">${t}</text><text class="t-s" x="${x + 10}" y="202">${s}</text>`;
    $("#icd-before").innerHTML = `<svg viewBox="0 0 520 224" role="img" aria-label="Three engineers keep four documents in agreement by hand.">
      <path class="sync" d="M80 58V146M260 58V100H191V146M440 58V100H328V146M80 100H465V146M110 180H136M246 180H273M383 180H410"/>
      ${box(0, "AVIONICS BOX", "hardware engineer")}${box(180, "VEHICLE HARNESS", "harness engineer")}${box(360, "GROUND CABINET", "ground engineer")}
      ${doc(0, "ICD-AV.pdf", "rev C")}${doc(136, "harness.pdf", "rev F")}${doc(273, "ICD-GS.pdf", "rev D")}${doc(410, "pins.xlsx", "v12")}</svg>`;
    code($("#icd-code"), [
      'Avionics = Module("avionics/box.star")',
      'Harness = Module("vehicle/umbilical.star")',
      'Ground = Module("ground/cabinet.star")',
      "",
      '[[e:flight = Umbilical("flight")]]',
      '[[e:pad = Umbilical("pad")]]',
      "",
      'Avionics(name = "AV-1", [[e:gse = flight]])',
      'Harness(name = "W-UMB", [[e:vehicle = flight]], [[e:ground = pad]])',
      'Ground(name = "GS-CAB", [[e:vehicle = pad]])',
    ]);
  }
  const breakHost = $('[data-stand="break"]');
  breakHost.innerHTML = mkStand({}, { viewBox: "0 50 1000 360" });
  const plantCalls = bad => [
      'actuators = Four("actuators")',
      'CabinetModule(name = "CAB-1", supply = supply, analog = analog,',
      bad ? [`    [[x:actuators = actuators]], auxiliary = auxiliary)`, { diag: ["err", bad] }] : "    actuators = actuators, auxiliary = auxiliary)",
      'FieldHarness(name = "W-FIELD-1", analog = analog,',
      "    actuators = actuators, auxiliary = auxiliary, jb = field)",
  ];
  const cabIo = (line, cls) => ["supply = io(Dc24V)", "analog = io(Four)", cls ? [line, { cls }] : line, "auxiliary = io(Four)"];
  const valveTop = ['vv = NormallyClosedSolenoid("VV-202", a = l005, b = l006,', '    A1 = vent_coil.out, A2 = vent_coil.ret, purpose = "vents the tank")'];
  const cases = {
    reset: {
      files: [["cabinet.star", "the cabinet's own sheet", 23, cabIo("actuators = io(Four)")], ["plant.star", "the stand", 84, plantCalls()]],
      problems: [["ok", "checked plant: 78 instances, 0 errors"]], state: {},
    },
    rename: {
      files: [["cabinet.star", "someone renames a port", 23, cabIo("[[w:valves]] = io(Four)", "chg")],
        ["plant.star", "the stand", 84, plantCalls('unknown io/config argument "actuators" for cabinet.star')]],
      problems: [["err", 'plant.star:86: unknown io/config argument "actuators" for cabinet.star', "stops the build"]], state: { break: "" },
    },
    iface: {
      files: [["cabinet.star", "the connector grows to six contacts", 23, cabIo("actuators = io([[w:Six]])", "chg")],
        ["plant.star", "the stand", 84, plantCalls('interface mismatch for io "actuators": expected Six (declared at cabinet.star:25)')]],
      problems: [["err", 'plant.star:86: interface mismatch for io "actuators": expected Six', "stops the build"]], state: { break: "" },
    },
    valve: {
      files: [["plant.star", "the fluidics engineer adds a valve", 61, [...valveTop,
        ['l007 = Line("L-007")', { cls: "add" }],
        ['pv = NormallyClosedSolenoid("PV-203", [[f:a = tank.N3]], [[f:b = l007]],', { cls: "add" }],
        ['    purpose = "purges the tank")', { cls: "add", diag: ["warn", "PV-203: no conductor reaches pin A1, no conductor reaches pin A2"] }]]]],
      problems: [["warn", "PV-203: no conductor reaches pin A1", "fluidics engineer, a minute ago"], ["warn", "PV-203: no conductor reaches pin A2", `<button type="button" class="go" data-case="wired">Connect the pins</button>`]],
      state: { purge: "open" },
    },
    wired: {
      files: [["plant.star", "the electrical engineer connects it", 61, [...valveTop,
        'l007 = Line("L-007")',
        ['[[e:purge = DigitalOut24V("purge")]]', { cls: "add" }],
        'pv = NormallyClosedSolenoid("PV-203", [[f:a = tank.N3]], [[f:b = l007]],',
        ["    [[e:A1 = purge.out]], [[e:A2 = purge.ret]],", { cls: "add" }],
        '    purpose = "purges the tank")']]],
      problems: [["ok", "checked plant: 79 instances, 0 errors", "same part, same file, no second library"]], state: { purge: "wired" },
    },
  };
  function showCase(name) {
    const c = cases[name];
    $("#break-files").innerHTML = c.files.map(f => `<div class="file"><p class="file-name">${f[0]}<span>${f[1]}</span></p><pre class="code"></pre></div>`).join("");
    $$("#break-files .code").forEach((el, i) => code(el, c.files[i][3], c.files[i][2]));
    $("#break-problems").innerHTML = c.problems.map(p => `<p class="${p[0]}"><span>${esc(p[1])}</span>${p[2] ? `<span class="who">${p[2]}</span>` : ""}</p>`).join("");
    const svg = $("svg", breakHost);
    svg.dataset.purge = c.state.purge || "none";
    "break" in c.state ? (svg.dataset.break = "") : delete svg.dataset.break;
  }
  group($("#break"), d => showCase(d.case));
  $("#break-problems").addEventListener("click", e => { const b = e.target.closest("button[data-case]"); if (b) showCase(b.dataset.case); });
  showCase("reset");

  /* The flight computer inside AV-1, as pf read it back from its layout. A
     circuit is followed from where it starts outside the box, wire by wire,
     to the copper and the pin it ends on. The board's own nets are named as
     the layout names them; the chain as the sheets do. */
  {
    const B = window.PF_BOARD;
    const circuits = {
      link: { title: "Station link, RS-485 A", nets: ["power_data_a"],
        say: "From a card in the station’s cabinet, across the umbilical and the vehicle harness, through the wall of the box, to a pin of the transceiver. One node, from end to end.",
        chain: [["", "CAB-1/K5 · 1"], ["", "W21"], ["", "X2.3"], ["", "W26"], ["", "X11 · 3"], ["", "W-UMB-1/W3", "mate"], ["", "J-UMB · A", "mate"],
          ["", "W-VEH-1/W27.1"], ["", "P3 · E"], ["", "AV-1/J3 · E", "mate"], ["board", "A1/J3 · 5"], ["board", "A1/U3 · A"]] },
      fill: { title: "LOX fill valve, FV-101", nets: ["lox_fill_out"],
        say: "The valve’s coil, through the vehicle harness and the box’s J1, to the high-side switch that drives it. The switch limits the current to 1.4 A, so a short in the harness costs this output and nothing else.",
        chain: [["", "FV-101 · A"], ["", "P6 · A", "mate"], ["", "W-VEH-1/W3"], ["", "P1 · E"], ["", "AV-1/J1 · E", "mate"], ["board", "A1/J1 · 5"], ["board", "A1/LOX-V/U1 · OUT1"]] },
      pressure: { title: "LOX pressure, PT-101", nets: ["lox_p_p"],
        say: "The 4–20 mA loop of the tank’s pressure transmitter, to the current limiter that powers it. The same module reads the LCH4 tank, with other names.",
        chain: [["", "PT-101 · 1"], ["", "P4 · 1", "mate"], ["", "W-VEH-1/W1.1"], ["", "P1 · A"], ["", "AV-1/J1 · A", "mate"], ["board", "A1/J1 · 1"], ["board", "A1/LOX-P/U1 · ADJ"]] },
    };
    const f = v => +v.toFixed(2);
    const padSvg = ([x, y, w, h, rot, r, , , drill], cls) =>
      `<rect class="${cls}" x="${f(x - w / 2)}" y="${f(y - h / 2)}" width="${w}" height="${h}" rx="${r}"${rot ? ` transform="rotate(${-rot} ${x} ${y})"` : ""}/>`;
    const tracks = (layer, keep) => (B.tracks[layer] || []).filter(t => keep(t[5]))
      .map(([x1, y1, x2, y2, w]) => `<path d="M${x1} ${y1}L${x2} ${y2}" stroke-width="${w}"/>`).join("");
    const fills = (layer, keep) => B.fills.filter(z => z.layer === layer && keep(z.n)).map(z => `<path d="${z.d}"/>`).join("");
    const all = () => true;
    const [W, H] = B.size;
    const holes = [...B.vias.map(([x, y, , d]) => [x, y, d]), ...B.pads.filter(p => p[8]).map(p => [p[0], p[1], p[8]])]
      .map(([x, y, d]) => `<circle cx="${x}" cy="${y}" r="${d / 2}"/>`).join("");
    const host = $("#board-draw");
    host.innerHTML = `<svg class="board" viewBox="-3 -3 ${W + 6} ${H + 6}" role="img" aria-label="The flight computer, ${W} by ${H} mm, its copper drawn layer by layer.">
      <path class="bd-body" d="${B.outline}"/>
      <g class="bd-base">
        <g class="cu cu-b">${tracks("B.Cu", all)}</g>
        <g class="cu cu-2 plane">${fills("In2.Cu", all)}</g>
        <g class="cu cu-1 plane">${fills("In1.Cu", all)}</g>
        <g class="cu cu-f">${tracks("F.Cu", all)}${B.pads.filter(p => p[6] !== "B").map(p => padSvg(p, "")).join("")}</g>
        <g class="bd-via">${B.vias.map(([x, y, d]) => `<circle cx="${x}" cy="${y}" r="${d / 2}"/>`).join("")}</g>
        <path class="bd-silk" d="${B.silk}"/>
      </g>
      <g class="bd-trace" id="board-trace"></g>
      <g class="bd-hole">${holes}</g>
      <g id="board-hover"></g>
    </svg>`;
    const svg = $("svg", host);
    const nf = B.copper.length;
    $("#board-counts").innerHTML = [["Size", `${W} × ${H}`, "mm"], ["Layers", nf, "copper"], ["Parts", B.parts.length, ""],
      ["Vias", B.vias.length, ""]].map(([t, v, u]) => `<div><dt>${t}</dt><dd>${v}<small>${u}</small></dd></div>`).join("");

    function follow(key) {
      const c = circuits[key];
      const on = new Set(c.nets.map(n => B.nets.indexOf(n)));
      const keep = n => on.has(n);
      const lit = `${tracks("B.Cu", keep)}${tracks("F.Cu", keep)}
        ${B.pads.filter(p => on.has(p[7])).map(p => padSvg(p, "")).join("")}
        ${B.vias.filter(v => on.has(v[4])).map(([x, y, d]) => `<circle cx="${x}" cy="${y}" r="${d / 2}"/>`).join("")}`;
      $("#board-trace").innerHTML = `<g class="bd-halo">${lit}</g>${lit}`;
      $("#board-title").textContent = c.title;
      $("#board-say").textContent = c.say;
      $("#board-chain").innerHTML = c.chain.map(([a, t, m]) => `<li${a ? ` data-in="${a}"` : ""}${m ? ` class="${m}"` : ""}><span>${esc(t)}</span></li>`).join("");
      const ends = c.chain.filter(([a]) => a === "board").map(([, t]) => t.split(" · ")[0].replace(/^A1\//, ""));
      read(B.parts.find(p => p.n === ends[ends.length - 1]));
    }

    /* Point at a part: its name in the sheet, what it is, and what it is for. */
    function read(p) {
      $("#board-hover").innerHTML = p ? `<rect x="${p.b[0]}" y="${p.b[1]}" width="${f(p.b[2] - p.b[0])}" height="${f(p.b[3] - p.b[1])}"/>` : "";
      $("#board-read").innerHTML = p ? `<b>${esc(p.n)}</b><span>${esc(p.v)}</span>${p.p ? `<small>${esc(p.p)}</small>` : ""}` : "";
    }
    let held = null;
    svg.addEventListener("pointermove", e => {
      const pt = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse());
      const under = B.parts.filter(p => pt.x >= p.b[0] && pt.x <= p.b[2] && pt.y >= p.b[1] && pt.y <= p.b[3])
        .sort((a, b) => (a.b[2] - a.b[0]) * (a.b[3] - a.b[1]) - (b.b[2] - b.b[0]) * (b.b[3] - b.b[1]))[0];
      if (under !== held) { held = under; if (under) read(under); }
    });
    group($("#board-follow"), d => follow(d.follow));
    follow("link");
  }

  /* ── 05 Modules ─────────────────────────────────────────────────── */
  {
    let seen = { n: 1 };
    const base = { n: 1, len: 5.5 };
    /* The smallest gauge that keeps the drop at a 1 A coil under 3 % of 24 V. */
    const gaugeFor = len => [0.5, 0.75, 1, 1.5].find(a => (2 * len * 0.0175) / a / 24 <= 0.03);
    function draw() {
      const n = +$("#k-probes").value, len = +$("#k-length").value, g = gaugeFor(len), cond = 8 + 2 * n, cards = Math.ceil(n / 4);
      $("#o-probes").value = n;
      $("#o-length").value = `${len} m`;
      const dn = n !== base.n, dl = len !== base.len, plate = (on, t) => (on ? `[[h:${t}]]` : t);
      $("#params-cmd").innerHTML = `<span class="prompt">$</span> pf build site.star${dn || dl ? " --against out/design.json" : ""}`;
      code($("#params-call"), [
        'Stand = Module("stand/plant.star")',
        "",
        'Stand(name = "STAND-1",',
        `    ${plate(dn, `n_probes = ${n}`)},`,
        `    ${plate(dl, `stand_length = mm(${len * 1000})`)})`,
      ]);
      const fresh = i => (i >= seen.n ? " new" : "");
      const cx = 400 + len * 13, hy = 150, th = Math.max(6, cond * 1.5);
      let probes = "";
      for (let i = 0; i < n; i++) {
        const y = 62 + i * 25;
        probes += `<g class="${fresh(i).trim()}"><rect class="dot-fl" x="106" y="${y - 4}" width="8" height="8"/><path class="s" d="M114 ${y}H150"/><rect class="sf${fresh(i)}" x="150" y="${y - 7}" width="26" height="14"/>
          <text class="t-s" x="182" y="${y - 6}">TT-${101 + i}</text><path class="el${fresh(i)}" d="M176 ${y}H236L262 ${hy}"/></g>`;
      }
      let terms = "";
      for (let i = 0; i < cond; i++) terms += `<rect class="sf${i >= 8 + 2 * seen.n ? " new" : ""}" x="${cx + 22 + i * 9}" y="196" width="7" height="34"/>`;
      let ks = `<rect class="sf" x="${cx + 22}" y="96" width="34" height="56"/>`;
      for (let i = 0; i < cards + 4; i++) {
        const rtd = i < cards;
        ks += `<rect class="sf${rtd && i >= Math.ceil(seen.n / 4) ? " new" : ""}" x="${cx + 60 + i * 17}" y="96" width="14" height="56"${rtd ? ' style="stroke:var(--run-fill)"' : ""}/>`;
      }
      $("#params-draw").innerHTML = `<svg viewBox="0 0 1000 290" role="img" aria-label="The stand with ${n} probes and a ${len} metre harness.">
        <rect class="sf" x="40" y="36" width="70" height="${Math.max(120, 50 + n * 25)}" rx="35"/><text x="75" y="${36 + Math.max(120, 50 + n * 25) / 2 + 4}" text-anchor="middle">TK-100</text>
        ${probes}
        <rect class="el" x="262" y="${hy - th / 2}" width="${cx - 262}" height="${th}" style="fill:var(--electrical);fill-opacity:.18"/>
        <text class="t-b" x="${(262 + cx) / 2}" y="${hy - th / 2 - 22}" text-anchor="middle">W-FIELD-1</text>
        <text class="t-s" x="${(262 + cx) / 2}" y="${hy - th / 2 - 8}" text-anchor="middle">${cond} conductors · ${g} mm²</text>
        <path class="hair" style="stroke:var(--control-line)" d="M262 ${hy + th / 2 + 14}H${cx}M262 ${hy + th / 2 + 9}v10M${cx} ${hy + th / 2 + 9}v10"/>
        <text x="${(262 + cx) / 2}" y="${hy + th / 2 + 32}" text-anchor="middle">${len.toFixed(1)} m</text>
        <rect class="box" x="${cx}" y="50" width="300" height="200"/>${window.PF.ticks(cx, 50, 300, 200)}
        <text class="t-b" x="${cx + 14}" y="74">CAB-1</text><text class="t-s" x="${cx + 286}" y="74" text-anchor="end">${cards} RTD card${cards > 1 ? "s" : ""} · ${cond} terminals</text>
        <path class="hair" d="M${cx + 14} 124H${cx + 286}M${cx + 14} 213H${cx + 286}"/>${ks}${terms}</svg>`;
      const delta = (v, b) => (v > b ? `<small>+${Math.round((v - b) * 100) / 100}</small>` : v < b ? `<small style="color:var(--warn)">${Math.round((v - b) * 100) / 100}</small>` : "");
      const cell = (k, v, b, unit = "") => `<div><dt>${k}</dt><dd>${v}${unit}${delta(v, b)}</dd></div>`;
      $("#params-counts").innerHTML = cell("Probes", n, 1) + cell("Field cables", 3 + n, 4) + cell("Terminals per strip", cond, 10) +
        cell("RTD cards", cards, 1) + cell("Harness conductors", cond, 10) + cell("Gauge", g, 0.5, " mm²");
      seen = { n };
    }
    code($("#params-module"), [
      'n_probes = config("n_probes", int, default = 1)',
      'stand_length = config("stand_length", mm,',
      "    default = mm(5500))",
      "",
      "# One circuit, one probe, one field cable each.",
      'rtds = [Rtd2Wire("rtd%d" % (i + 1))',
      "        for i in range(n_probes)]",
      "",
      "# As long as the stand, as thick as the drop asks.",
      'FieldHarness(name = "W-FIELD-1", length = stand_length,',
      "    gauge = gauge_for(stand_length, amps(1),",
      "        drop = 0.03))",
    ]);
    $("#k-probes").addEventListener("input", draw);
    $("#k-length").addEventListener("input", draw);
    draw();
  }

  /* ── 06 Traceability ────────────────────────────────────────────── */
  {
    const c = (x, y, cls = "") => `<rect class="c ${cls}" x="${x - 5}" y="${y - 5}" width="10" height="10"/>`;
    $("#pr-graph").innerHTML = `<svg viewBox="0 0 760 118" role="img" aria-label="Branches: a design branch merges into dev, and dev into main through a pull request.">
      <path class="lane" d="M190 28H730M190 62H730M190 96H470"/>
      <path class="s" d="M290 62C315 62 315 96 340 96M430 96C475 96 475 62 520 62M230 28C255 28 255 62 280 62"/>
      <path class="pr-arrow" d="M520 62C580 62 580 28 640 28"/>
      <text class="t-b" x="0" y="32">main</text><text class="t-s" x="50" y="32">the hardware, as built</text>
      <text class="t-b" x="0" y="66">dev</text><text class="t-s" x="50" y="66">newest approved design</text>
      <text class="t-b" x="0" y="100">purge-valve</text><text class="t-s" x="92" y="100">a design</text>
      ${c(230, 28)}<g class="before-merge">${c(330, 28, "head")}<text x="330" y="14" text-anchor="middle">a3f9c1e</text><text class="t-s" x="580" y="20" text-anchor="middle" style="fill:var(--warn)">pull request</text></g>
      <g class="after-merge">${c(330, 28)}${c(640, 28, "head")}<text x="640" y="14" text-anchor="middle">7be2d04</text></g>
      ${c(280, 62)}${c(400, 62)}${c(520, 62)}${c(340, 96)}${c(430, 96)}</svg>`;
    const views = {
      code: () => {
        $("#pr-body").innerHTML = ["plant.star", "cabinet.star", "plant.layout.star", "cabinet.layout.star"]
          .map(f => `<div class="file"><p class="file-name">${f}</p><pre class="code"></pre></div>`).join("");
        const [a, b, al, bl] = $$("#pr-body .code");
        code(a, [
          '    A1 = vent_coil.out, A2 = vent_coil.ret, purpose = "vents the tank")',
          ['l007 = Line("L-007")', { cls: "add" }],
          ['purge = DigitalOut24V("purge")', { cls: "add" }],
          ['pv = NormallyClosedSolenoid("PV-203", a = tank.N3, b = l007,', { cls: "add" }],
          ['    A1 = purge.out, A2 = purge.ret, purpose = "purges the tank")', { cls: "add" }],
          ["", { cls: "gap" }],
          'JunctionBox(name = "JB-1", field = field, earth = jb_earth,',
          ["    purge = purge,", { cls: "add" }],
        ], 62);
        code(b, [
          'k4 = EL2008("K4", pc_24v = pc_24v, pc_0v = pc_0v, pc_pe = pe_rail)',
          ["", { cls: "gap" }],
          ['x1_13 = TopJobS_2002_1201("X1.13", p1 = purge.out, p2 = k4.out3)', { cls: "add" }],
          ['x1_14 = TopJobS_2002_1204("X1.14", p1 = purge.ret, p2 = k6.p3)', { cls: "add" }],
        ], 60);
        code(al, [
          'Tube("L-006", vv.b, vent.port, length = mm(3000), pn = bar(40))',
          ['Tube("L-007", pv.b, purge_out.port, length = mm(700), pn = bar(40))', { cls: "add" }],
          ["", { cls: "gap" }],
          'TwoCore05("W104", length = mm(3000), a1 = vv.A1, a2 = vv.A2, …)',
          ['TwoCore05("W105", length = mm(2500), a1 = pv.A1, a2 = pv.A2, …)', { cls: "add" }],
        ], 12);
        code(bl, [
          ["        Row(x1_1, x1_2, … x1_11, x1_12),", { cls: "del" }],
          ["        Row(x1_1, x1_2, … x1_11, x1_12, x1_13, x1_14),", { cls: "add" }],
        ], 41);
      },
      tech: () => {
        $("#pr-body").innerHTML = `<div class="grid"><div>${mkStand({ purge: "added" }, { viewBox: "410 44 400 340", label: "The tank and the junction box, with the added valve, its tube and its cable marked." })}</div></div>
          <ol class="work">
            <li><b>Mount</b><span>PV-203, solenoid valve<small>on TK-100, nozzle N3</small></span></li>
            <li><b>Fit</b><span>L-007, tube DN 6, 700 mm<small>PV-203 port b to the purge outlet</small></span></li>
            <li><b>Add</b><span>X2.13 and X2.14 in JB-1<small>on the rail after X2.12</small></span></li>
            <li><b>Pull</b><span>W107, 2 × 0.5 mm², 2400 mm<small>JB-1 to PV-203, ferrule on each end</small></span></li>
            <li><b>Add</b><span>X1.13 and X1.14 in CAB-1<small>on rail 2 after X1.12</small></span></li>
            <li><b>Wire</b><span>W30, WH 0.5 mm², 159 mm<small>K4 point 3 to X1.13</small></span></li>
            <li class="none">Nothing else changes.</li></ol>`;
      },
    };
    group($("#pr-view"), d => views[d.view]());
    views.code();
    const checks = merged => ($("#pr-checks").innerHTML =
      `<li>pf check<small>0 errors</small></li><li>pf build --against main<small>14 records added, 0 removed</small></li><li>change order written<small>6 steps</small></li>` +
      (merged ? `<li>merged<small>main is 7be2d04</small></li>` : ""));
    checks(false);
    $("#pr-merge").addEventListener("click", e => {
      $("#fig-pr").dataset.merged = "";
      $("#pr-state").textContent = "Merged";
      e.target.textContent = "main is the system again";
      e.target.disabled = true;
      checks(true);
    });

    $("#travel").innerHTML = [["Design", "main at <em>7be2d04</em>"], ["Production", "SN 0012 to 0019, built at <em>7be2d04</em>"],
      ["Test", "every run records device and bench hash"], ["Operation", "an anomaly starts with a diff"]]
      .map(([b, s]) => `<li><b>${b}</b><span>${s}</span></li>`).join("");
    /* Forty-four runs: a steady group, and ten that fill slower. */
    const X = i => 46 + i * 9.4, Y = v => 222 - (v - 8) * 16;
    let seed = 7, dots = "";
    const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647 - 0.5);
    for (let i = 0; i < 44; i++) {
      const odd = i >= 28 && i < 38, v = (odd ? 15.7 : 12) + rnd() * 1.1;
      dots += `<rect class="run${odd ? " odd" : ""}" x="${X(i) - 2.5}" y="${Y(v) - 2.5}" width="5" height="5"/>`;
    }
    $("#runs-plot").innerHTML = `<svg viewBox="0 0 480 260" role="img" aria-label="Fill time per test run. Ten runs sit clearly above the rest.">
      <path class="axis" d="M36 20V230H470"/>${[10, 12, 14, 16, 18].map(v => `<text class="t-s" x="30" y="${Y(v) + 3}" text-anchor="end">${v}</text>`).join("")}
      <text class="t-s" x="36" y="12">seconds</text><text class="t-s" x="470" y="248" text-anchor="end">run 201 to 244</text>
      ${dots}<rect class="grp" x="${X(28) - 9}" y="${Y(16.6)}" width="${X(37) - X(28) + 18}" height="${Y(14.8) - Y(16.6)}"/>
      <text class="t-s" x="${X(33)}" y="${Y(16.6) - 8}" text-anchor="middle" style="fill:var(--fault)">runs 229 to 238</text></svg>`;
    const diffPane = $("#runs-diff");
    diffPane.innerHTML = `<p class="wait">Ten runs fill slower than the rest. Nobody remembers changing anything.</p>`;
    $("#runs-plot .grp").addEventListener("click", () => {
      $("#runs-plot").dataset.picked = "";
      diffPane.innerHTML = `<div class="reveal">
        <div class="row"><b>Device</b><span class="same">7be2d04 in every run<br>no difference</span></div>
        <div class="row"><b>Bench</b><span class="diff">4c1d9aa in the normal runs<br>9e07b3f in these ten</span></div>
        <div><p><span style="color:var(--run)">$</span> git diff 4c1d9aa 9e07b3f -- bench/plant.star</p><pre class="code" id="runs-code"></pre></div>
        <div class="row"><b>Cause</b><span class="cause">L-003 was rebuilt with a thinner tube, the one that was in stock. The change was reviewed and merged; nobody linked it to fill time. The device is fine.</span></div></div>`;
code($("#runs-code"), [
        'l002 = Tube("L-002", length = mm(400), pn = bar(250))',
        ['l003 = Tube("L-003", length = mm(600), pn = bar(40))', { cls: "del" }],
        ['l003 = Tube("L-003", length = mm(600), pn = bar(40),', { cls: "add" }],
        ["    dn = DN(4))", { cls: "add" }],
        'l004 = Tube("L-004", length = mm(800), pn = bar(40))',
      ], 46);
    });
  }

  /* ── 07 Production ──────────────────────────────────────────────── */
  {
    /* The wires the layout could measure; a 6 mm link between neighbours is a jumper, not a cut. */
    const wires = cab.wires.filter(w => w.len > 20 && wirePath(w));
    let at = Math.max(0, wires.findIndex(w => w.id === "W13")), timer = null;
    const pt = port => { const [p, n] = port.split(":"); return [p, n]; };
    function show() {
      const w = wires[at], [pa, na] = pt(w.a), [pb, nb] = pt(w.b);
      const inner = wires.map((x, i) => i > at ? "" :
        `<path class="wire ${i === at ? "now" : "done"}" ${i === at ? 'pathLength="1"' : ""} style="stroke:${colour[x.col]}" d="${wirePath(x, i)}"/>`).join("");
      $("#build-draw").innerHTML = panel({ on: [pa, pb], inner, label: `CAB-1 with wire ${w.id} shown from ${pa} to ${pb}.` });
      $("#build-card").innerHTML = `<p class="step-n">Wire ${at + 1} of ${wires.length}</p><p class="wire-id">${w.id}</p>
        <p class="spec"><span>${chip(w.col)}</span><span>${w.mm2} mm²</span><span>cut ${Math.round(w.len)} mm</span></p>
        <dl><dt>From</dt><dd>${pa}<small>point ${esc(na)} · ${w.ta}</small></dd><dt>To</dt><dd>${pb}<small>point ${esc(nb)} · ${w.tb}</small></dd></dl>
        <p class="why">${w.id === "W13" ? "This is the wire that switches FV-201. The builder doesn't need to know that." : "Lengths, colours and ferrules are from the build of this example."}</p>`;
      $("#build-progress").style.width = `${((at + 1) / wires.length) * 100}%`;
    }
    const step = d => { at = (at + d + wires.length) % wires.length; show(); };
    const stop = () => { clearInterval(timer); timer = null; $("#w-play").textContent = "Play"; };
    $("#w-next").addEventListener("click", () => { stop(); step(1); });
    $("#w-prev").addEventListener("click", () => { stop(); step(-1); });
    $("#w-play").addEventListener("click", () => {
      if (timer) return stop();
      $("#w-play").textContent = "Pause";
      step(1);
      timer = setInterval(() => step(1), 1500);
    });
    show();

    const exports = {
      cut: ["# cut.py, 14 lines of your own over `pf connections`", "id;colour;mm2;length_mm;end_a;end_b",
        ...wires.slice(0, 9).map(w => `${w.id};${w.col};${w.mm2};${Math.round(w.len)};${w.ta};${w.tb}`), `# ${wires.length - 9} more`],
      erp: ["# order.py, over `pf bom`", '{"assembly": "CAB-1", "design": "7be2d04", "lines": [',
        '  {"maker": "WAGO",            "mpn": "2002-1201", "qty": 10},', '  {"maker": "WAGO",            "mpn": "2002-1204", "qty": 7},',
        '  {"maker": "Beckhoff",        "mpn": "EL2008",    "qty": 1},', '  {"maker": "Beckhoff",        "mpn": "EK1100",    "qty": 1},',
        '  {"maker": "Phoenix Contact", "mpn": "3240389",   "qty": 3, "cut_mm": 500},', '  {"maker": "Phoenix Contact", "mpn": "0801733",   "qty": 2, "cut_mm": 440},', "  # 15 more", "]}"],
      label: ["# labels.py, two per wire, one for each end", ...wires.slice(9, 15).flatMap(w => [`${w.id.padEnd(4)}  ${w.a.padEnd(8)}  >  ${w.b}`, `${w.id.padEnd(4)}  ${w.b.padEnd(8)}  >  ${w.a}`]).slice(0, 9), `# ${wires.length * 2 - 9} more`],
    };
    const showExp = k => code($("#exp-code"), exports[k]);
    group($("#exp-tabs"), d => showExp(d.exp));
    showExp("cut");
  }

  /* ── 08 Software ────────────────────────────────────────────────────
     The cards of CAB-1 in bus order. A card's name is its identity; its
     address is allocated from where it stands in the chain, so adding K8
     moves three addresses and no signal. */
  {
    const cards = [
      { id: "K1", type: "EK1100", what: "coupler" },
      { id: "K2", type: "EL3204", what: "RTD in", sig: ["TT-101"] },
      { id: "K8", type: "EL3356", what: "bridge in", sig: ["WT-101"], added: true },
      { id: "K3", type: "EL3054", what: "4–20 mA in", sig: ["PT-101"] },
      { id: "K4", type: "EL2008", what: "24 V out", sig: ["FV-201", "VV-202"] },
      { id: "K5", type: "EL1008", what: "24 V in", sig: ["ZS-201"] },
      { id: "K6", type: "EL9187", what: "0 V", passive: true },
      { id: "K7", type: "EL9011", what: "end cap", passive: true },
    ];
    const signals = [
      ["tk_100.temperature", "TT-101", "°C", "K2", 1],
      ["tk_100.mass", "WT-101", "kg", "K8", 1],
      ["tk_100.pressure", "PT-101", "bar", "K3", 2],
      ["fv_201.command", "FV-201", "bool", "K4", 1],
      ["vv_202.command", "VV-202", "bool", "K4", 5],
      ["fv_201.is_open", "ZS-201", "bool", "K5", 1],
    ];
    const addresses = on => {
      const m = {};
      let a = 1001;
      cards.forEach(c => { if (!c.passive && (on || !c.added)) m[c.id] = a++; });
      return m;
    };
    function show(on) {
      const now = addresses(on), was = addresses(false);
      code($("#soft-sheet"), [
        'k2 = EL3204("K2", purpose = "TT-101 and the spare RTD channel")',
        ...(on ? [['k8 = EL3356("K8", bridge = weight, purpose = "WT-101, the load cell under TK-100")', { cls: "add" }]] : []),
        'k3 = EL3054("K3", purpose = "PT-101 4–20 mA loop")',
      ], 58);
      code($("#soft-layout"), [
        "Panel(",
        on ? ["    Rail(Row(k1, k2, [[h:k8]], k3, k4, k5, k6, k7)),", { cls: "chg" }] : "    Rail(Row(k1, k2, k3, k4, k5, k6, k7)),",
      ], 22);

      let x = 40, blocks = "";
      cards.filter(c => on || !c.added).forEach(c => {
        const w = 104, moved = now[c.id] && was[c.id] && now[c.id] !== was[c.id];
        const addr = c.passive ? "no address" : moved ? `<tspan class="was">${was[c.id]}</tspan> ${now[c.id]}` : now[c.id];
        blocks += `<g class="card${c.added ? " new" : ""}" data-card="${c.id}"><rect class="sf" x="${x}" y="34" width="${w}" height="92"/>
          <text class="t-b" x="${x + 10}" y="54">${c.id}</text><text class="t-s" x="${x + w - 10}" y="54" text-anchor="end">${c.type}</text>
          <text class="t-s" x="${x + 10}" y="70">${c.what}</text>
          ${(c.sig || []).map((t, i) => `<text x="${x + 10}" y="${96 + i * 15}">${t}</text>`).join("")}
          <text class="${moved ? "moved" : c.passive ? "t-s" : ""}" x="${x + w / 2}" y="148" text-anchor="middle">${addr}</text></g>`;
        x += w + 8;
      });
      $("#soft-chain").innerHTML = `<svg viewBox="0 0 1000 166" role="img" aria-label="The cards of CAB-1 in bus order, each with its bus address.">
        <path class="el" d="M40 22H${x - 8}"/><text class="t-s t-el" x="${x + 2}" y="26">EtherCAT</text><text class="t-s" x="40" y="148" text-anchor="end" dx="-6"></text>${blocks}</svg>`;

      code($("#soft-hal"), [
        "// Generated by pf from plant.star. Do not edit.",
        "pub struct Stand {",
        "    pub tk_100: Tank,",
        "    pub fv_201: Valve,             // FV-201, ZS-201",
        "    pub vv_202: Valve,             // VV-202",
        "}",
        "pub struct Tank {",
        "    pub pressure: Signal<Bar>,     // PT-101",
        "    pub temperature: Signal<DegC>, // TT-101",
        ...(on ? [["    pub mass: Signal<Kg>,          // WT-101", { cls: "add" }]] : []),
        "}",
      ]);
      $("#soft-map").innerHTML = `<tr><th>Signal</th><th>Tag</th><th>Unit</th><th>Card, channel</th><th class="num">Bus address</th></tr>` +
        signals.filter(g => on || g[3] !== "K8").map(g => {
          const fresh = g[3] === "K8", moved = !fresh && now[g[3]] !== was[g[3]];
          return `<tr data-card="${g[3]}"${fresh ? ' class="new"' : ""}><td>${g[0]}</td><td>${g[1]}</td><td>${g[2]}</td><td>${g[3]}, ${g[4]}</td>` +
            `<td class="num${moved ? " moved" : ""}">${moved ? `<s>${was[g[3]]}</s>` : ""}${now[g[3]]}</td></tr>`;
        }).join("");
      code($("#soft-code"), [
        "// Written once, against signals. It has never seen an address.",
        "while stand.tk_100.pressure.read() < bar(28.0) {",
        "    stand.fv_201.open();",
        "}",
        "stand.fv_201.close();",
      ]);
      $("#soft-yours").textContent = on ? "0 lines changed" : "";
    }
    group($("#soft"), d => show(d.soft === "1"));
    /* A signal's row points at the card it is on, and a card at its rows. */
    const fig = $("#fig-soft"), point = id => $$("[data-card]", fig).forEach(e => e.classList.toggle("hot", !!id && e.dataset.card === id));
    fig.addEventListener("pointerover", e => { const t = e.target.closest("[data-card]"); point(t ? t.dataset.card : null); });
    fig.addEventListener("pointerleave", () => point(null));
    show(false);
  }

  /* ── 09 Verification ────────────────────────────────────────────── */
  {
    const simHost = $('[data-stand="sim"]');
    simHost.innerHTML = mkStand({ lens: "fluidic", flow: "" }, { viewBox: "0 52 1000 96", label: "The gas line. Gas moves through FV-201 into the tank." });
    const X = t => 44 + t * 14, Y = p => 218 - p * 6;
    function run() {
      const kv = +$("#k-kv").value, tau = 2.4 / kv, t28 = -tau * Math.log(1 - 28 / 30), rate = 30 / tau;
      $("#o-kv").value = kv.toFixed(2);
      $("svg", simHost).style.setProperty("--flow", `${Math.min(3, 0.55 / kv).toFixed(2)}s`);
      code($("#sim-code"), [
        "# A sketch of where this goes. @hardware/process.star:",
        "NormallyClosedSolenoid = ComponentType(",
        '    "hardware.NormallyClosedSolenoid",',
        '    pins = ["A1", "A2"], ports = ["a", "b"],',
        '    attributes = {"kv": Attribute(float, required = True)},',
        '    [[h:model = Orifice(kv = "kv", opens_on = "A1")]])',
        "",
        "# plant.star: the same line as in section 01, plus one number.",
        'fv = NormallyClosedSolenoid("FV-201", [[f:a = l003]], [[f:b = l004]],',
        `    [[e:A1 = fill.out]], [[e:A2 = fill.ret]], [[h:kv = ${kv.toFixed(2)}]])`,
        "",
        "# checks.star: what CI runs on every push.",
        "fill = Scenario(energise = [fv], duration = s(30))",
        "fill.expect(tank.pressure, reaches = bar(28), within = s(20))",
        "fill.expect(tank.pressure, rate_below = bar(8))",
      ]);
      let d = "";
      for (let t = 0; t <= 30; t += 0.5) d += `${t ? "L" : "M"}${X(t).toFixed(1)} ${Y(30 * (1 - Math.exp(-t / tau))).toFixed(1)}`;
      const slow = t28 > 20, fast = rate > 8;
      $("#sim-plot").innerHTML = `<svg viewBox="0 0 480 250" role="img" aria-label="Tank pressure over thirty seconds.">
        ${[10, 20, 30].map(p => `<path class="gridl" d="M44 ${Y(p)}H464"/><text class="t-s" x="38" y="${Y(p) + 3}" text-anchor="end">${p}</text>`).join("")}
        ${[10, 20, 30].map(t => `<text class="t-s" x="${X(t)}" y="234" text-anchor="middle">${t} s</text>`).join("")}
        <path class="axis" d="M44 20V218H464"/><text class="t-s" x="44" y="12">TK-100, bar</text>
        <path class="goal" d="M44 ${Y(28)}H${X(20)}V218"/><text class="t-s t-goal" x="${X(20) + 8}" y="${Y(28) + 18}">28 bar within 20 s</text>
        <path class="curve" d="${d}"/>
        ${t28 <= 30 ? `<rect class="reach${slow ? " fail" : ""}" x="${X(t28) - 4}" y="${Y(28) - 4}" width="8" height="8"/>` : ""}</svg>`;
      $("#sim-checks").innerHTML =
        `<li class="${slow ? "fail" : ""}">TK-100 reaches 28 bar within 20 s<small>${t28 > 30 ? "not in 30 s" : t28.toFixed(1) + " s"}</small></li>` +
        `<li class="${fast ? "fail" : ""}">pressure rises slower than 8 bar/s<small>${rate.toFixed(1)} bar/s</small></li>` +
        `<li>TK-100 stays below its PN 40<small>30 bar</small></li>`;
    }
    $("#k-kv").addEventListener("input", run);
    run();
  }

  /* ── 10 Agents ──────────────────────────────────────────────────── */
  {
    const script = [
      ["you", "PT-101 reads 2 bar high since last week. Find out why."],
      ["agent", "I'll look at how PT-101 is wired and what changed on that path."],
      ["tool", 'rg -n \'"PT-101"\' .', 'plant.star:71:  PressureTransmitter(<mark>"PT-101"</mark>, process = tank.N2, p = pressure.p, n = pressure.n,'],
      ["tool", "pf connections plant.star", "PT-101:1  >  W102/1  >  JB-1/X2.3  >  W1/3  >  CAB-1/X1.3  >  <mark>K3:2</mark>"],
      ["tool", "git log --oneline -2 -- cabinet.star", "<mark>c41e2aa</mark>  K3: EL3054 swapped for EL3024, the one we had in stock\n0c75115  one way to connect"],
      ["agent", "Found it. K3 was swapped last week. The loop is 4 to 20 mA, and the new card reads 0 to 20 mA. That is your offset."],
      ["tool", 'rg -l "EL3024"', "stand-2/cabinet.star\nstand-4/cabinet.star"],
      ["agent", "Two more stands use that card the same way. I put the EL3054 back on all three."],
      ["made", "Pull request opened", "3 cabinets · checks pass · a change order for each"],
    ];
    const term = $("#agent-term");
    let runId = 0;
    const wait = ms => new Promise(r => setTimeout(r, ms));
    async function play() {
      const id = ++runId;
      term.innerHTML = "";
      for (const [kind, text, more] of script) {
        if (id !== runId) return;
        const row = document.createElement("div");
        term.append(row);
        if (kind === "tool") {
          row.className = "tool";
          row.innerHTML = `<div class="cmd">${esc(text)}</div><div>${more}</div>`;
          await wait(calm ? 0 : 650);
        } else if (kind === "made") {
          row.className = "made";
          row.innerHTML = `${esc(text)}<small>${esc(more)}</small>`;
        } else {
          row.className = `msg ${kind}`;
          const who = `<span class="who">${kind === "you" ? "You" : "Agent"}</span>`;
          for (let i = calm ? text.length : 1; i <= text.length; i++) {
            if (id !== runId) return;
            row.innerHTML = `${who}<span>${esc(text.slice(0, i))}${i < text.length ? '<i class="cur"></i>' : ""}</span>`;
            if (i < text.length) await wait(kind === "you" ? 22 : 9);
          }
          await wait(calm ? 0 : 600);
        }
      }
    }
    onSeen(term, play, 0.5);
    $("#agent-replay").addEventListener("click", play);

    const rungs = [
      { name: "Skill", where: "In words, with the reason", say: "The agent reads the rule and writes the ferrule. On every end, every time.", n: "1", per: "line per wire end",
        lines: ["### A stranded end gets a ferrule", "A fine-stranded conductor that lands in a clamp", "is finished with a ferrule of its gauge.", "**Why:** loose strands, and a clamp that lets go.", "", 'HookupWire("W13", k4.out1,', "    [[h:FERRULE_05(x1_5.p2)]])"] },
      { name: "Check", where: "In pf-checks, as a finding", say: "Forget it and the build says so. In CI, before anyone crimps anything.", n: "1", per: "line per wire end, checked",
        lines: ['HookupWire("W13", k4.out1,', ["    [[w:x1_5.p2]])", { diag: ["warn", "W13#a lands on X1.5:2 and nothing says how it is finished"] }]] },
      { name: "Crate", where: "In the library, as a default", say: "The terminal knows what it takes, so you name its port. CAB-1 still gets its 57 ferrules on the bill of material.", n: "0", per: "lines. Nobody writes it",
        lines: ["TopJobS_2002_1201 = ComponentType(...,", "    landing = Landing(forms = [", '        [[h:Form(FERRULES, stranding = "fine")]],', '        Form(Bare, stranding = "solid")]))', "", 'HookupWire("W13", k4.out1, x1_5.p2)'] },
    ];
    $("#ladder").innerHTML = rungs.map((r, i) => `<div class="rung" data-rung="${i}"><p class="where">${r.where}</p><h3>${r.name}</h3><pre class="code"></pre><p>${r.say}</p><p class="writes"><b>${r.n}</b>${r.per}</p></div>`).join("");
    $$("#ladder .code").forEach((el, i) => code(el, rungs[i].lines));
    const showRung = i => {
      $$("#ladder .rung").forEach((r, k) => r.classList.toggle("on", k === +i));
      $$("#rung button").forEach((b, k) => b.setAttribute("aria-pressed", k === +i));
    };
    group($("#rung"), d => showRung(d.rung));
    $("#ladder").addEventListener("click", e => { const r = e.target.closest(".rung"); if (r) showRung(r.dataset.rung); });
    showRung(0);
    /* Walk down the ladder once when it comes into view. */
    onSeen($("#fig-ladder"), () => { if (!calm) [1, 2].forEach((i, k) => setTimeout(() => showRung(i), 1600 + k * 1600)); }, 0.6);
  }
})();
