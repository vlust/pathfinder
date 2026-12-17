"""How SKID-1 is built: the process lines, the valves' and the
transmitters' cordsets, and what the station reaches of it."""
load("@hardware/phoenix.star", "SAC_3P_50_PUR_M12FS", "SAC_3P_M12MS_50_PUR")
load("@hardware/process.star", "Tube")

# --- Lines -----------------------------------------------------------------------------
Tube("L-301", lox_supply.port, fv301.a, length = mm(800), pn = bar(40), dn = DN(10))
Tube("L-302", fv301.b, t301.p1, length = mm(400), pn = bar(40), dn = DN(10))
Tube("L-303", t301.p3, pt301_tx.process, length = mm(150), pn = bar(40))
Tube("L-311", ch4_supply.port, fv302.a, length = mm(800), pn = bar(40), dn = DN(10))
Tube("L-312", fv302.b, t302.p1, length = mm(400), pn = bar(40), dn = DN(10))
Tube("L-313", t302.p3, pt302_tx.process, length = mm(150), pn = bar(40))

# --- The valves' cordsets ----------------------------------------------------------------
# Pin 4 (black) carries the output and pin 3 (blue) its return; pin 1
# (brown), the box's +24 V, is cut back at the valve. The coil's output is
# its terminal 1, its return 2.
w301 = SAC_3P_M12MS_50_PUR("W301", length = mm(5000),
    a1 = w301_p.back1, a3 = w301_p.back3, a4 = w301_p.back4, b3 = fv301.t2, b4 = fv301.t1)
w302 = SAC_3P_M12MS_50_PUR("W302", length = mm(5000),
    a1 = w302_p.back1, a3 = w302_p.back3, a4 = w302_p.back4, b3 = fv302.t2, b4 = fv302.t1)
NotConnected(w301.b1)
NotConnected(w302.b1)

# --- The transmitters' cordsets -----------------------------------------------------------
# Each socket meets its transmitter's M12: pin 1 (brown) the loop's +, pin 3
# (blue) its -, pin 4 (black) the case, which is cut back at JB-1: the case
# is earthed through the process connection.
w311 = SAC_3P_50_PUR_M12FS("W311", length = mm(5000),
    a1 = w311_s.back1, a3 = w311_s.back3, a4 = w311_s.back4, b1 = jb.pt301.p, b3 = jb.pt301.n)
w312 = SAC_3P_50_PUR_M12FS("W312", length = mm(5000),
    a1 = w312_s.back1, a3 = w312_s.back3, a4 = w312_s.back4, b1 = jb.pt302.p, b3 = jb.pt302.n)
NotConnected(w311.b4)
NotConnected(w312.b4)

# The umbilical's hoses land on the tees; the field harness's leads in JB-1.
bind(field, jb.field)
bind(field2, jb.field2)
bind(fill, lox = t301.p2, ch4 = t302.p2)
bind(ethercat, a1.x40)
bind(power, w304_s)
Skid(name = "SKID-1")
