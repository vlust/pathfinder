"""Place and route a KiCad board from a script: the tool an agent lays a
board out with.

A layout script loads the board `pcb layout` made, states the outline and
where each part stands, and asks for the nets to be routed. Nothing here
chooses a position: the script does. Routing is a maze search on a grid, one
connection at a time, on the two outer layers; a net that has a plane is
taken to it by a via beside each pad.

    kit = Kit("layout/FC-1.kicad_pcb")      # without what was routed before
    kit.outline(80, 60, radius=3)
    kit.place("U1", 40, 30, rot=45)
    kit.plane("GND", "In1.Cu")
    kit.route()
    kit.save()

Everything is in millimetres from the board's top left corner, y down, as
KiCad shows it. Run with the Python that has `pcbnew` (KiCad 10).
"""
import heapq
import math
from array import array

import pcbnew

MM = 1_000_000


def nm(v):
    return int(round(v * MM))


def _without_routing(text):
    """A board file's text without its tracks, vias, zones and outline: what
    a layout script lays again. Taken out of the text, because removing a
    thousand items through pcbnew's Python binding corrupts it."""
    out, i, n = [], 0, len(text)
    start = text.index("(") + 1
    out.append(text[:start])
    i = start
    depth, quoted, begin = 0, False, start
    while i < n:
        c = text[i]
        if quoted:
            if c == "\\":
                i += 1
            elif c == '"':
                quoted = False
        elif c == '"':
            quoted = True
        elif c == "(":
            if depth == 0:
                out.append(text[begin:i])
                begin = i
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                form = text[begin:i + 1]
                head = form[1:form.find(" ") if " " in form[:24] else 24].split()[0].strip()
                drop = head in ("segment", "via", "arc", "zone") or (
                    head.startswith("gr_") and '(layer "Edge.Cuts")' in form)
                if not drop:
                    out.append(form)
                begin = i + 1
            elif depth < 0:
                break
        i += 1
    out.append(text[begin:])
    return "".join(out)


class Kit:
    def __init__(self, path, origin=(100.0, 100.0), grid=0.1, keep=False):
        """Load the board `pcb layout` made. Unless `keep`, what was routed
        and drawn on it before is left out: the script lays it again."""
        self.path = path
        if keep:
            self.board = pcbnew.LoadBoard(path)
        else:
            import os, tempfile
            with open(path) as f:
                bare = _without_routing(f.read())
            fd, tmp = tempfile.mkstemp(suffix=".kicad_pcb", dir=os.path.dirname(os.path.abspath(path)))
            with os.fdopen(fd, "w") as f:
                f.write(bare)
            try:
                self.board = pcbnew.LoadBoard(tmp)
            finally:
                os.remove(tmp)
                pro = tmp[:-len(".kicad_pcb")]
                for ext in (".kicad_pro", ".kicad_prl"):
                    if os.path.exists(pro + ext):
                        os.remove(pro + ext)
        self.ox, self.oy = origin
        self.g = grid
        self.by_path = {}
        # A part is named as its sheet names it: the Zener path `pcb` wrote on
        # the footprint, without the inner name a stdlib generic adds (`R1.R`).
        for fp in self.board.GetFootprints():
            self.by_path[fp.GetFieldText("Path")] = fp
        for path, fp in list(self.by_path.items()):
            if "." in path:
                self.by_path.setdefault(path.rsplit(".", 1)[0], fp)
        self.planes = {}
        self.vias_at = set()
        self.via_xy = []
        self.keepouts = []
        self.stitches = []
        self.laid = None
        self.w = self.h = None
        self.log = []

    # --- stating the layout ---------------------------------------------------------
    def pt(self, x, y):
        return pcbnew.VECTOR2I(nm(self.ox + x), nm(self.oy + y))

    def outline(self, w, h, radius=0.0):
        self.w, self.h = w, h
        r = radius
        def seg(a, b):
            s = pcbnew.PCB_SHAPE(self.board)
            s.SetShape(pcbnew.SHAPE_T_SEGMENT)
            s.SetStart(self.pt(*a)); s.SetEnd(self.pt(*b))
            s.SetLayer(pcbnew.Edge_Cuts); s.SetWidth(nm(0.1))
            self.board.Add(s)
        def arc(c, start, mid_angle):
            s = pcbnew.PCB_SHAPE(self.board)
            s.SetShape(pcbnew.SHAPE_T_ARC)
            s.SetCenter(self.pt(*c)); s.SetStart(self.pt(*start))
            s.SetArcAngleAndEnd(pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), True)
            s.SetLayer(pcbnew.Edge_Cuts); s.SetWidth(nm(0.1))
            self.board.Add(s)
        seg((r, 0), (w - r, 0)); seg((w, r), (w, h - r)); seg((w - r, h), (r, h)); seg((0, h - r), (0, r))
        if r:
            arc((w - r, r), (w - r, 0), 0); arc((w - r, h - r), (w, h - r), 0)
            arc((r, h - r), (r, h), 0); arc((r, r), (0, r), 0)

    def fp(self, name):
        if name not in self.by_path:
            raise KeyError("no footprint %s; have %s" % (name, sorted(self.by_path)))
        return self.by_path[name]

    def place(self, name, x, y, rot=0.0, back=False):
        fp = self.fp(name)
        if back != (fp.GetLayer() == pcbnew.B_Cu):
            fp.Flip(fp.GetPosition(), pcbnew.FLIP_DIRECTION_LEFT_RIGHT)
        fp.SetPosition(self.pt(x, y))
        fp.SetOrientationDegrees(rot)

    def put(self, name, cx, cy, rot=0.0, back=False):
        """Place a part so that the middle of its pads stands at (cx, cy)."""
        self.place(name, cx, cy, rot, back)
        fp = self.fp(name)
        xs, ys = [], []
        for pad in fp.Pads():
            b = pad.GetBoundingBox()
            xs += [b.GetLeft(), b.GetRight()]; ys += [b.GetTop(), b.GetBottom()]
        mx, my = (min(xs) + max(xs)) // 2, (min(ys) + max(ys)) // 2
        want = self.pt(cx, cy)
        fp.Move(pcbnew.VECTOR2I(int(want.x - mx), int(want.y - my)))

    def pad(self, name, number):
        """Where a pad stands, in board millimetres."""
        for pad in self.fp(name).Pads():
            if pad.GetNumber() == str(number):
                return self._xy(pad.GetPosition())
        raise KeyError("%s has no pad %s" % (name, number))

    def keepout(self, x0, y0, x1, y1, vias_only=False):
        """Nothing is routed here, on either side; or no via is drilled."""
        self.keepouts.append((x0, y0, x1, y1, vias_only))

    def net_tie(self, name, pad=2.0):
        """A net tie is one piece of copper under all its pads. A track
        reaches its own pad from outside; nothing runs between the pads,
        and no via is drilled in the copper."""
        box = self.fp(name).GetBoundingBox(False)
        x0, y0 = self._xy(pcbnew.VECTOR2I(box.GetLeft(), box.GetTop()))
        x1, y1 = self._xy(pcbnew.VECTOR2I(box.GetRight(), box.GetBottom()))
        self.keepout(x0, y0, x1, y1, vias_only=True)
        self.keepout(x0 + pad, y0, x1 - pad, y1)
        self.keepout(x0, y0 + pad, x1, y1 - pad)

    def stitch(self, name, pad, offsets):
        """Vias in a pad, at offsets from its middle: under an exposed pad,
        to take its heat to the plane."""
        self.stitches.append((name, str(pad), offsets))

    def plane(self, net, layer, inset=0.5):
        """A zone of `net` over the whole board on `layer`."""
        b = self.board
        z = pcbnew.ZONE(b)
        z.SetLayer(b.GetLayerID(layer))
        z.SetNet(b.FindNet(net))
        z.SetAssignedPriority(0)
        o = z.Outline(); o.NewOutline()
        for x, y in [(inset, inset), (self.w - inset, inset), (self.w - inset, self.h - inset), (inset, self.h - inset)]:
            p = self.pt(x, y); o.Append(p.x, p.y)
        z.SetLocalClearance(nm(0.25))
        z.SetMinThickness(nm(0.2))
        z.SetPadConnection(pcbnew.ZONE_CONNECTION_THERMAL)
        z.SetThermalReliefGap(nm(0.25)); z.SetThermalReliefSpokeWidth(nm(0.4))
        b.Add(z)
        if layer in ("In1.Cu", "In2.Cu"):
            self.planes[net] = layer

    def fill(self):
        pcbnew.ZONE_FILLER(self.board).Fill(self.board.Zones())

    def trim(self):
        """Take away track stubs that end on nothing: what a rerouted
        connection can leave behind."""
        gone = 0
        for _ in range(20):
            self.board.BuildConnectivity()
            conn = self.board.GetConnectivity()
            loose = [t for t in self.board.GetTracks()
                     if t.GetClass() == "PCB_TRACK" and conn.TestTrackEndpointDangling(t, False)]
            if not loose:
                break
            for t in loose:
                self.board.Remove(t)
            gone += len(loose)
        return gone

    def save(self, path=None):
        self.fill()
        pcbnew.SaveBoard(path or self.path, self.board)

    # --- the grid --------------------------------------------------------------------
    # One grid per outer layer and per thing that may be laid: a signal track,
    # a wide track, a via. A cell holds 0 while that thing may be centred
    # there, the net's number while only that net may, and -1 when nobody may.
    def _grids(self, widths, clearance, via):
        g = self.g
        self.nx, self.ny = int(round(self.w / g)) + 1, int(round(self.h / g)) + 1
        self.kinds = dict(widths)
        self.kinds["via"] = via
        self.clear_mm = clearance
        self.grid = {}
        slack = g * 0.75
        for layer in (0, 1):
            for kind, size in self.kinds.items():
                a = array("h", [0]) * (self.nx * self.ny)
                self.grid[layer, kind] = (a, size / 2 + clearance + slack)
        # The edge: nothing within its clearance.
        edge = 0.5
        for (layer, kind), (a, reach) in self.grid.items():
            m = int(math.ceil((edge + self.kinds[kind] / 2) / g))
            for y in range(self.ny):
                row = y * self.nx
                if y < m or y >= self.ny - m:
                    for x in range(self.nx):
                        a[row + x] = -1
                else:
                    for x in list(range(m)) + list(range(self.nx - m, self.nx)):
                        a[row + x] = -1

    def _mark(self, a, i, net):
        v = a[i]
        if net < 0:
            a[i] = -1
        elif v == 0:
            a[i] = net
        elif v != net:
            a[i] = -1

    def _stamp_rect(self, layer, x0, y0, x1, y1, net, kinds=None):
        g = self.g
        for kind in (kinds or self.kinds):
            a, reach = self.grid[layer, kind]
            ax0 = max(0, int(math.ceil((x0 - reach) / g))); ax1 = min(self.nx - 1, int(math.floor((x1 + reach) / g)))
            ay0 = max(0, int(math.ceil((y0 - reach) / g))); ay1 = min(self.ny - 1, int(math.floor((y1 + reach) / g)))
            for y in range(ay0, ay1 + 1):
                row = y * self.nx
                for x in range(ax0, ax1 + 1):
                    self._mark(a, row + x, net)

    def _stamp_disc(self, layer, cx, cy, radius, net):
        g = self.g
        for kind in self.kinds:
            a, reach = self.grid[layer, kind]
            r = radius + reach
            ax0 = max(0, int(math.ceil((cx - r) / g))); ax1 = min(self.nx - 1, int(math.floor((cx + r) / g)))
            ay0 = max(0, int(math.ceil((cy - r) / g))); ay1 = min(self.ny - 1, int(math.floor((cy + r) / g)))
            r2 = r * r
            for y in range(ay0, ay1 + 1):
                dy = y * g - cy
                row = y * self.nx
                for x in range(ax0, ax1 + 1):
                    dx = x * g - cx
                    if dx * dx + dy * dy <= r2:
                        self._mark(a, row + x, net)

    def _stamp_path(self, layer, cells, width, net):
        g = self.g
        for x, y in cells:
            self._stamp_disc(layer, x * g, y * g, width / 2, net)

    def _xy(self, v):
        return v.x / MM - self.ox, v.y / MM - self.oy

    def _pads(self):
        b = self.board
        self.netno = {}
        self.pads = {}
        escapes = []
        for fp in b.GetFootprints():
            for pad in fp.Pads():
                name = pad.GetNetname()
                if name:
                    n = self.netno.setdefault(name, len(self.netno) + 1)
                else:
                    n = -1
                box = pad.GetBoundingBox()
                x0, y0 = self._xy(pcbnew.VECTOR2I(box.GetLeft(), box.GetTop()))
                x1, y1 = self._xy(pcbnew.VECTOR2I(box.GetRight(), box.GetBottom()))
                cx, cy = self._xy(pad.GetPosition())
                layers = [l for l, lid in ((0, pcbnew.F_Cu), (1, pcbnew.B_Cu)) if pad.IsOnLayer(lid)]
                if not layers and pad.GetDrillSize().x:
                    layers = [0, 1]
                    r = pad.GetDrillSize().x / MM / 2
                    x0, y0, x1, y1 = cx - r, cy - r, cx + r, cy + r
                for l in layers:
                    self._stamp_rect(l, x0, y0, x1, y1, n)
                if name and len(layers) == 1 and fp.GetPadCount() >= 6:
                    escapes.append((fp, layers[0], n, cx, cy, x0, y0, x1, y1))
                if name:
                    self.pads.setdefault(name, []).append({
                        "ref": fp.GetReference(), "path": fp.GetFieldText("Path"), "num": pad.GetNumber(), "x": cx, "y": cy,
                        "layers": layers, "box": (x0, y0, x1, y1)})
        self._reserve(escapes, self.escape)
        for x0, y0, x1, y1, vias_only in self.keepouts:
            for l in (0, 1):
                self._stamp_rect(l, x0, y0, x1, y1, -1, ("via",) if vias_only else None)
        for name, number, offsets in self.stitches:
            fp = self.fp(name)
            for pad in fp.Pads():
                if pad.GetNumber() == number and pad.GetNetname():
                    cx, cy = self._xy(pad.GetPosition())
                    for dx, dy in offsets:
                        self._via(cx + dx, cy + dy, pad.GetNetname())
                    break

    def _reserve(self, escapes, length):
        """Keep the way out of every pad of a many-pinned part for its own
        net: a stub straight out from the pad, away from the part's middle,
        that only that net may use. Without it the first nets routed close
        the others' pins in."""
        g = self.g
        width = self.kinds["signal"]
        for fp, layer, net, cx, cy, x0, y0, x1, y1 in escapes:
            mx, my = self._xy(fp.GetPosition())
            dx, dy = cx - mx, cy - my
            if abs(dx) < 0.3 and abs(dy) < 0.3:
                continue
            if abs(dx) >= abs(dy):
                sx, sy = (1 if dx > 0 else -1), 0
                start = (x1 if dx > 0 else x0)
                n0 = int(round(abs(start - cx) / g))
            else:
                sx, sy = 0, (1 if dy > 0 else -1)
                start = (y1 if dy > 0 else y0)
                n0 = int(round(abs(start - cy) / g))
            ix, iy = self._cell(cx, cy)
            cells = []
            # The more pins a part has, the further out its nets need to get
            # before they can turn.
            reach = length * (2.0 if fp.GetPadCount() >= 32 else 1.0)
            for i in range(n0, n0 + int(round(reach / g)) + 1):
                X, Y = ix + sx * i, iy + sy * i
                if 0 <= X < self.nx and 0 <= Y < self.ny:
                    cells.append((X, Y))
            self._stamp_path(layer, cells, width, net)

    # --- routing ---------------------------------------------------------------------
    def route(self, widths=None, wide=(), skip=(), order=None, clearance=0.2, via=(0.6, 0.3),
              via_cost=40, only=None, layer_cost=(1.0, 1.0), escape=1.2, first=None):
        """Route every net that has two or more pads and no plane.

        widths: {"signal": 0.2, "wide": 0.5}; `wide` names the nets laid wide.
        Returns the connections it could not make, as (net, pad, pad).
        """
        widths = widths or {"signal": 0.2, "wide": 0.5}
        self.via_d, self.via_drill = via
        self._grids(widths, clearance, self.via_d)
        self.escape = escape
        self._pads()
        self.layer_cost = layer_cost
        self.via_cost = via_cost
        failed = []
        names = [n for n in self.pads if n not in skip and (only is None or n in only)]
        def span(n):
            ps = self.pads[n]
            return (max(p["x"] for p in ps) - min(p["x"] for p in ps)) + (max(p["y"] for p in ps) - min(p["y"] for p in ps))
        # First what the script asks for, then the nets of `first` (the part
        # everything meets at), then the shortest.
        rank = {n: i for i, n in enumerate(order or [])}
        hub = {n for n in names if any(p["path"] == first for p in self.pads[n])}
        names.sort(key=lambda n: (rank.get(n, len(rank)), n not in hub, span(n)))
        # Planes first: a via beside every surface pad of a net that has one.
        for name in names:
            if name in self.planes:
                kind = "wide" if name in wide else "signal"
                for pad in self.pads[name]:
                    if len(pad["layers"]) == 2:
                        continue
                    if not self._to_plane(name, pad, kind):
                        failed.append((name, pad["ref"] + "." + pad["num"], "plane"))
        # What is fixed from here on: pads, the edge, the escapes and the
        # planes' vias. A routed net lies on top of it and can be taken up.
        self.base = {key: array("h", a) for key, (a, reach) in self.grid.items()}
        self.base_vias = set(self.vias_at)
        self.base_xy = list(self.via_xy)
        self.laid = {}
        self.ripped = {}
        self.wide = set(wide)
        queue = [n for n in names if n not in self.planes and len(self.pads[n]) >= 2]
        gave_up = {}
        while queue:
            name = queue.pop(0)
            kind = "wide" if name in wide else "signal"
            missed, victims = self._net(name, kind)
            gave_up[name] = missed
            for v in victims:
                gave_up.pop(v, None)
                if v not in queue:
                    queue.append(v)
        for missed in gave_up.values():
            failed += missed
        self.failed = failed
        return failed

    def _rip(self, name):
        """Take a routed net up again: its tracks and vias leave the board."""
        for item in self.laid.pop(name, {"items": []})["items"]:
            self.board.Remove(item)
        self.ripped[name] = self.ripped.get(name, 0) + 1

    def _rebuild(self):
        """The grid again, from what is fixed and what is still laid."""
        for key, (a, reach) in self.grid.items():
            a[:] = self.base[key]
        self.vias_at = set(self.base_vias)
        self.via_xy = list(self.base_xy)
        for name, laid in self.laid.items():
            net = self.netno[name]
            for layer, cells, width in laid["paths"]:
                self._stamp_path(layer, cells, width, net)
            for x, y in laid["vias"]:
                self.vias_at.add((round(x, 4), round(y, 4)))
                self.via_xy.append((x, y))
                for l in (0, 1):
                    self._stamp_disc(l, x, y, self.via_d / 2, net)

    def _hole_ok(self, x, y):
        """A drill keeps its distance from every other drill, its own net's
        too: the copper rule does not hold two vias of one net apart."""
        need = self.via_drill + 0.3 + 0.05
        for vx, vy in self.via_xy:
            d = math.hypot(vx - x, vy - y)
            if 1e-6 < d < need:
                return False
        return True

    def _owners(self, path, name):
        """The routed nets a path would run into."""
        g = self.g
        r = int(math.ceil((self.kinds["via"] / 2 + self.kinds["wide"] / 2 + self.clear_mm + g) / g))
        near = {}
        for l, x, y in path:
            near.setdefault(l, set()).add((x, y))
        hit = set()
        for other, laid in self.laid.items():
            if other == name:
                continue
            found = False
            for layer, cells, width in laid["paths"]:
                mine = near.get(layer)
                if not mine:
                    continue
                reach = int(math.ceil((width / 2 + self.kinds["signal"] / 2 + self.clear_mm + g * 0.75) / g))
                for cx, cy in cells:
                    for dx in range(-reach, reach + 1):
                        for dy in range(-reach, reach + 1):
                            if (cx + dx, cy + dy) in mine:
                                found = True; break
                        if found: break
                    if found: break
                if found: break
            if not found:
                for vx, vy in laid["vias"]:
                    ix, iy = self._cell(vx, vy)
                    for l in near:
                        if any(abs(x - ix) <= r and abs(y - iy) <= r for x, y in near[l]):
                            found = True; break
                    if found: break
            if found:
                hit.add(other)
        return hit

    def _cell(self, x, y):
        return int(round(x / self.g)), int(round(y / self.g))

    def _net(self, name, kind):
        net = self.netno[name]
        pads = self.pads[name]
        # Grow one tree: start at the first pad, always add the pad nearest to it.
        tree = set()
        def cells_of(pad):
            cx, cy = self._cell(pad["x"], pad["y"])
            return {(l, cx, cy) for l in pad["layers"]}
        tree |= cells_of(pads[0])
        keys = [(pads[0]["x"], pads[0]["y"])]
        left = pads[1:]
        failed = []
        victims = []
        while left:
            left.sort(key=lambda p: min(abs(p["x"] - kx) + abs(p["y"] - ky) for kx, ky in keys))
            pad = left.pop(0)
            path = self._search(cells_of(pad), tree, net, kind, keys)
            laid = kind
            if path is None and kind != "signal":
                # A wide track that cannot reach a fine pad necks down to it.
                path = self._search(cells_of(pad), tree, net, "signal", keys)
                laid = "signal"
            if path is None:
                # Through what others laid, at a price; they are routed again after.
                path = self._search(cells_of(pad), tree, net, "signal", keys, soft=True)
                laid = "signal"
                if path is not None:
                    owners = self._owners(path, name)
                    if any(self.ripped.get(o, 0) >= 4 for o in owners):
                        path = None
                    else:
                        for o in owners:
                            self._rip(o)
                            victims.append(o)
                        self._rebuild()
                        self.log.append("%s takes up %s" % (name, ", ".join(sorted(owners))))
            if path is None:
                failed.append((name, pad["ref"] + "." + pad["num"], pads[0]["ref"] + "." + pads[0]["num"]))
                continue
            self._lay(path, name, laid, pad)
            tree |= set(path)
            tree |= cells_of(pad)
            keys.append((pad["x"], pad["y"]))
        return failed, victims

    def _search(self, starts, goals, net, kind, keys, max_pops=600000, soft=False):
        nx, g = self.nx, self.g
        grids = [self.grid[0, kind][0], self.grid[1, kind][0]]
        vias = [self.grid[0, "via"][0], self.grid[1, "via"][0]]
        # Soft: only what is fixed stops the search; what others laid costs.
        hard = [self.base[0, kind], self.base[1, kind]] if soft else grids
        hvias = [self.base[0, "via"], self.base[1, "via"]] if soft else vias
        toll = 25.0
        kcells = [self._cell(x, y) for x, y in keys]
        def h(x, y):
            best = 1e9
            for kx, ky in kcells:
                dx, dy = abs(x - kx), abs(y - ky)
                d = max(dx, dy) + 0.414 * min(dx, dy)
                if d < best:
                    best = d
            return best
        heap = []
        cost = {}
        came = {}
        for s in starts:
            cost[s] = 0.0
            heapq.heappush(heap, (h(s[1], s[2]), 0.0, s, None))
        pops = 0
        moves = [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0),
                 (1, 1, 1.414), (1, -1, 1.414), (-1, 1, 1.414), (-1, -1, 1.414)]
        ny = self.ny
        while heap:
            f, c, cur, prev = heapq.heappop(heap)
            if c > cost.get(cur, 1e18):
                continue
            if cur in goals:
                path = [cur]
                while cur in came:
                    cur = came[cur]
                    path.append(cur)
                return path
            pops += 1
            if pops > max_pops:
                return None
            l, x, y = cur
            a = grids[l]
            lc = self.layer_cost[l]
            pdir = None
            if cur in came:
                p = came[cur]
                pdir = (x - p[1], y - p[2]) if p[0] == l else None
            for dx, dy, step in moves:
                X, Y = x + dx, y + dy
                if X < 0 or Y < 0 or X >= nx or Y >= ny:
                    continue
                hb = hard[l]
                v = hb[Y * nx + X]
                if v != 0 and v != net:
                    continue
                if dx and dy:
                    # A diagonal may not cut the corner of somebody else's copper.
                    v1 = hb[y * nx + X]; v2 = hb[Y * nx + x]
                    if (v1 != 0 and v1 != net) or (v2 != 0 and v2 != net):
                        continue
                nc = c + step * lc + (0.3 if pdir is not None and pdir != (dx, dy) else 0.0)
                if soft:
                    w = a[Y * nx + X]
                    if w != 0 and w != net:
                        nc += toll
                nxt = (l, X, Y)
                if nc < cost.get(nxt, 1e18):
                    cost[nxt] = nc
                    came[nxt] = cur
                    heapq.heappush(heap, (nc + h(X, Y), nc, nxt, cur))
            # Change layer through a via, where one fits on both.
            i = y * nx + x
            o = 1 - l
            if (hvias[0][i] in (0, net)) and (hvias[1][i] in (0, net)) and (hard[o][i] in (0, net)) \
                    and self._hole_ok(x * g, y * g):
                nc = c + self.via_cost
                if soft and not ((vias[0][i] in (0, net)) and (vias[1][i] in (0, net)) and (grids[o][i] in (0, net))):
                    nc += toll * 4
                nxt = (o, x, y)
                if nc < cost.get(nxt, 1e18):
                    cost[nxt] = nc
                    came[nxt] = cur
                    heapq.heappush(heap, (nc + h(x, y), nc, nxt, cur))
        return None

    def _track(self, a, b, layer, width, netname):
        t = pcbnew.PCB_TRACK(self.board)
        t.SetStart(self.pt(*a)); t.SetEnd(self.pt(*b))
        t.SetWidth(nm(width)); t.SetLayer(pcbnew.F_Cu if layer == 0 else pcbnew.B_Cu)
        t.SetNet(self.board.FindNet(netname))
        self.board.Add(t)
        if hasattr(self, "laid") and self.laid is not None:
            self.laid.setdefault(netname, {"items": [], "paths": [], "vias": []})["items"].append(t)

    def _via(self, x, y, netname):
        at = (round(x, 4), round(y, 4))
        if at in self.vias_at:
            return
        self.vias_at.add(at)
        self.via_xy.append((x, y))
        v = pcbnew.PCB_VIA(self.board)
        v.SetPosition(self.pt(x, y))
        v.SetWidth(pcbnew.F_Cu, nm(self.via_d)); v.SetDrill(nm(self.via_drill))
        v.SetLayerPair(pcbnew.F_Cu, pcbnew.B_Cu)
        v.SetNet(self.board.FindNet(netname))
        self.board.Add(v)
        if hasattr(self, "laid") and self.laid is not None:
            rec = self.laid.setdefault(netname, {"items": [], "paths": [], "vias": []})
            rec["items"].append(v); rec["vias"].append((x, y))
        net = self.netno[netname]
        for l in (0, 1):
            self._stamp_disc(l, x, y, self.via_d / 2, net)

    def _lay(self, path, name, kind, pad=None, end_pads=True):
        """Turn a path of cells into tracks and vias, and mark them on the grid."""
        g = self.g
        width = self.kinds[kind]
        net = self.netno[name]
        runs = []
        run = [path[0]]
        for cell in path[1:]:
            if cell[0] != run[-1][0]:
                runs.append(run)
                self._via(cell[1] * g, cell[2] * g, name)
                run = [cell]
            else:
                run.append(cell)
        runs.append(run)
        for run in runs:
            layer = run[0][0]
            if len(run) < 2:
                continue
            pts = [(run[0][1], run[0][2])]
            for i in range(1, len(run) - 1):
                a, b, c = run[i - 1], run[i], run[i + 1]
                if (b[1] - a[1], b[2] - a[2]) != (c[1] - b[1], c[2] - b[2]):
                    pts.append((b[1], b[2]))
            pts.append((run[-1][1], run[-1][2]))
            for a, b in zip(pts, pts[1:]):
                self._track((a[0] * g, a[1] * g), (b[0] * g, b[1] * g), layer, width, name)
            cells = [(c[1], c[2]) for c in run]
            self._stamp_path(layer, cells, width, net)
            if hasattr(self, "laid") and self.laid is not None:
                self.laid.setdefault(name, {"items": [], "paths": [], "vias": []})["paths"].append((layer, cells, width))
        # The ends land on the pads' own centres, which the grid only nears.
        for end in (path[0], path[-1]):
            for p in self.pads[name]:
                if self._cell(p["x"], p["y"]) == (end[1], end[2]) and end[0] in p["layers"]:
                    ex, ey = end[1] * g, end[2] * g
                    if abs(ex - p["x"]) > 1e-6 or abs(ey - p["y"]) > 1e-6:
                        self._track((ex, ey), (p["x"], p["y"]), end[0], width, name)

    def _to_plane(self, name, pad, kind):
        """A short track from a surface pad to the nearest place a via fits."""
        net = self.netno[name]
        l = pad["layers"][0]
        nx = self.nx
        vias = [self.grid[0, "via"][0], self.grid[1, "via"][0]]
        x0, y0, x1, y1 = pad["box"]
        vr = self.via_d / 2
        goals = set()
        cx, cy = self._cell(pad["x"], pad["y"])
        reach = int(3.0 / self.g)
        for y in range(max(0, cy - reach), min(self.ny, cy + reach + 1)):
            for x in range(max(0, cx - reach), min(nx, cx + reach + 1)):
                i = y * nx + x
                if vias[0][i] in (0, net) and vias[1][i] in (0, net):
                    # Not in the pad itself: solder would wick into the hole.
                    px, py = x * self.g, y * self.g
                    if x0 - vr < px < x1 + vr and y0 - vr < py < y1 + vr:
                        continue
                    if not self._hole_ok(px, py):
                        continue
                    goals.add((l, x, y))
        if not goals:
            self.log.append("no via place: %s %s.%s" % (name, pad["ref"], pad["num"]))
            return False
        path = self._search({(l, cx, cy)}, goals, net, kind, [], max_pops=20000)
        if path is None:
            self.log.append("no way to a via: %s %s.%s" % (name, pad["ref"], pad["num"]))
            return False
        path.reverse()
        self._lay(path, name, kind)
        end = path[-1]
        self._via(end[1] * self.g, end[2] * self.g, name)
        return True
