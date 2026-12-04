"""Flight computer FC-1: the board inside the avionics box. It reads both
tanks' pressure and temperature, opens and closes their fill and vent
valves, closes the battery contactor, and talks to the station over RS-485.

    J3 power and data ── F1 ── D2 ──── +28 V ─┬─ U1 buck ── +3.3 V ── U2 STM32G031 ── U3 RS-485 ── J3
                                                ├─ LOX-P, CH4-P loop supplies
                                                └─ LOX-V, CH4-V, K coil switches
    J1 LOX  ── LOX-P pressure, LOX-T temperature, LOX-V fill and vent
    J2 LCH4 ── CH4-P pressure, CH4-T temperature, CH4-V fill and vent

Each tank's receptacle has a header of its own, J1 and J2, and the bus and
the station's link come in on J3; a pigtail joins each header to its
D38999 receptacle on the box's wall, pin 1 to 7 as cavity A to G.

The bus is two 12 V batteries, 24 V nominal and 29.4 V at most on charge,
with its transients clamped at 36 V by D1. F1 fuses it, D1 also blows F1
if the bus is reversed, and D2 keeps a reversed bus off everything behind
it. Every part on the bus is rated above 36 V: the coil switches take
60 V, U1 65 V, and the loop limiters 40 V across them. U1 makes 3.3 V for
the logic. The bus reaches the board only through the closed contactor or
from the station's charger through the umbilical, and the board is what
closes the contactor: so the station wakes the vehicle, and the board then
holds the contactor closed for itself.

U2 reads each loop on an ADC pin, each RTD converter on one SPI bus with a
select each, each coil switch's current on an ADC pin, and the bus through
R3 and R4. It runs on its internal oscillator. Each coil output limits
its own current, so a short in the harness takes that output and nothing
else. The coil returns, the valves' on J1 and J2 and the contactor's on
J3, meet the bus return at NT1, near J3, so their current never crosses
the ground the measurements use. The data link's screen goes to the
chassis through R7 and C10: the vehicle earths it at the umbilical plate,
and this end only drains it.
"""
load("@pf/board.star", "Capacitor", "Led", "MountingHole", "PinHeader", "Rectifier", "Resistor", "TestPoint",
    "RoundPad", "CHIP_0603", "CHIP_0805", "CHIP_1206", "CHIP_1210", "X7R", "DO_214AB", "SOD_123FL", "SCHOTTKY",
    "GREEN", "THT", "M3")
load("@hardware/bourns.star", "CDSOT23_SM712", "SF_1206S300", "SMBJ36A", "SRN4018_220M")
load("@hardware/interfaces.star", "Loop420", "Rtd2Wire")
load("@hardware/jst.star", "B7B_XH_A")
load("@hardware/nettie.star", "NetTie4")
load("@hardware/st.star", "STM32G031K8T7")
load("@hardware/ti.star", "LMR16006X", "THVD1450")
load("//lib/interfaces.star", "Bus28", "PowerAtBoard", "TankAtBoard")

LoopInput = Module("loop-input.star")
RtdInput = Module("rtd-input.star")
CoilOutputs = Module("coil-outputs.star")

lox = io(TankAtBoard)
ch4 = io(TankAtBoard)
power = io(PowerAtBoard)

Presentation(kind = "circuit board")

# --- Nets ----------------------------------------------------------------------------
# The board's ground is the bus return, as J3 brings it.
gnd = power.bus_n
fused = Bus28("+28V-F")
bus = Bus28("+28V")
v3v3 = Net("+3V3")
chassis = Net("CHASSIS")
# The buck regulator.
sw = Net("SW")
boot = Net("CB")
feedback = Net("FB")
# The microcontroller's signals.
nrst = Net("NRST")
swdio = Net("SWDIO")
swclk = Net("SWCLK")
status = Net("STATUS")
status_led = Net("STATUS-LED")
bus_sense = Net("BUS-SENSE")
sclk = Net("SCLK")
mosi = Net("MOSI")
miso = Net("MISO")
lox_t_select = Net("LOX-T-CS")
lox_t_ready = Net("LOX-T-DRDY")
ch4_t_select = Net("CH4-T-CS")
ch4_t_ready = Net("CH4-T-DRDY")
lox_p_reading = Net("LOX-P-ADC")
ch4_p_reading = Net("CH4-P-ADC")
lox_fill_on = Net("LOX-FILL-EN")
lox_vent_on = Net("LOX-VENT-EN")
ch4_fill_on = Net("CH4-FILL-EN")
ch4_vent_on = Net("CH4-VENT-EN")
contactor_on = Net("K-EN")
contactor_spare_on = Net("K-SPARE-EN")
lox_v_sense = Net("LOX-V-SNS")
ch4_v_sense = Net("CH4-V-SNS")
contactor_sense = Net("K-SNS")
diagnose = Net("DIA-EN")
select = Net("SEL")
tx = Net("TX")
rx = Net("RX")
drive = Net("DE")

# --- Connectors ------------------------------------------------------------------------
# Pin 1 to 7 of each header is cavity A to G of its receptacle.
j1 = B7B_XH_A("J1", p1 = lox.p_p, p2 = lox.p_n, p3 = lox.t_p, p4 = lox.t_n, p5 = lox.fill_out,
    p6 = lox.vent_out, p7 = lox.valve_ret, purpose = "LOX tank, from the box's J1")
j2 = B7B_XH_A("J2", p1 = ch4.p_p, p2 = ch4.p_n, p3 = ch4.t_p, p4 = ch4.t_n, p5 = ch4.fill_out,
    p6 = ch4.vent_out, p7 = ch4.valve_ret, purpose = "LCH4 tank, from the box's J2")
j3 = B7B_XH_A("J3", p1 = power.bus_p, p2 = gnd, p3 = power.coil_out, p4 = power.coil_ret,
    p5 = power.data_a, p6 = power.data_b, p7 = power.data_screen, purpose = "power and data, from the box's J3")
nt1 = NetTie4("NT1", p1 = gnd, p2 = lox.valve_ret, p3 = ch4.valve_ret, p4 = power.coil_ret,
    purpose = "the coil returns meet the bus return")

# --- Bus entry ---------------------------------------------------------------------------
f1 = SF_1206S300("F1", p1 = power.bus_p, p2 = fused, purpose = "bus fuse, 3 A slow blow")
d1 = SMBJ36A("D1", a = gnd, k = fused, purpose = "bus TVS, and blows F1 if reversed")
d2 = Rectifier("D2", package = DO_214AB, technology = SCHOTTKY, reverse_voltage = V(60), forward_current = A(5),
    a = fused, k = bus, purpose = "reverse protection")
r3 = Resistor("R3", value = kohm(100), tolerance = percent(1), package = CHIP_0603, p1 = bus, p2 = bus_sense,
    purpose = "bus divider, 1:11")
r4 = Resistor("R4", value = kohm(10), tolerance = percent(1), package = CHIP_0603, p1 = bus_sense, p2 = gnd,
    purpose = "bus divider, 1:11")
c5 = Capacitor("C5", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = bus_sense, p2 = gnd,
    purpose = "bus divider filter")
tp1 = TestPoint("TP1", shape = RoundPad(mm(1.5)), p1 = bus, purpose = "+28 V")

# --- 3.3 V supply -------------------------------------------------------------------------
u1 = LMR16006X("U1", vin = bus, shdn_n = bus, gnd = gnd, cb = boot, sw = sw, fb = feedback,
    purpose = "3.3 V buck regulator")
c1 = Capacitor("C1", value = uF(2.2), package = CHIP_1210, voltage = V(100), dielectric = X7R, p1 = bus, p2 = gnd,
    purpose = "buck input")
c3 = Capacitor("C3", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = boot, p2 = sw,
    purpose = "bootstrap")
d3 = Rectifier("D3", package = SOD_123FL, technology = SCHOTTKY, reverse_voltage = V(60), forward_current = A(1),
    a = gnd, k = sw, purpose = "catch diode")
l1 = SRN4018_220M("L1", p1 = sw, p2 = v3v3, purpose = "buck inductor")
r1 = Resistor("R1", value = kohm(33.2), tolerance = percent(1), package = CHIP_0603, p1 = v3v3, p2 = feedback,
    purpose = "sets 3.30 V")
r2 = Resistor("R2", value = kohm(10), tolerance = percent(1), package = CHIP_0603, p1 = feedback, p2 = gnd,
    purpose = "sets 3.30 V")
c4 = Capacitor("C4", value = uF(22), package = CHIP_1206, voltage = V(10), dielectric = X7R, p1 = v3v3, p2 = gnd,
    purpose = "buck output")
tp2 = TestPoint("TP2", shape = RoundPad(mm(1.5)), p1 = v3v3, purpose = "+3.3 V")
tp3 = TestPoint("TP3", shape = RoundPad(mm(1.5)), p1 = gnd, purpose = "ground")

# --- Microcontroller -------------------------------------------------------------------
# Pin by pin, the function each port pin does; the alternate functions are
# the datasheet's tables 13 and 14. The coil enables stay off the pins the
# boot loader drives (PA2, PA3, PB6, PB7), and every enable is pulled down
# in its switch, so no coil is energised before the firmware runs.
u2 = STM32G031K8T7("U2", vdd = v3v3, vss = gnd, nrst = nrst,
    pa0 = lox_p_reading, pa1 = ch4_p_reading, pa2 = NotConnected(), pa3 = NotConnected(),
    pa4 = lox_v_sense, pa5 = sclk, pa6 = miso, pa7 = mosi, pa8 = lox_t_select, pa9 = tx,
    pa10 = rx, pa11 = lox_t_ready, pa12 = drive, pa13 = swdio, pa14 = swclk, pa15 = contactor_on,
    pb0 = ch4_v_sense, pb1 = contactor_sense, pb2 = bus_sense, pb3 = lox_fill_on, pb4 = lox_vent_on,
    pb5 = ch4_fill_on, pb6 = status, pb7 = NotConnected(), pb8 = ch4_vent_on, pb9 = ch4_t_ready,
    pc6 = ch4_t_select, pc14 = diagnose, pc15 = select, purpose = "flight computer")
c6 = Capacitor("C6", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = v3v3, p2 = gnd,
    purpose = "VDD bypass")
c7 = Capacitor("C7", value = uF(4.7), package = CHIP_0805, voltage = V(10), dielectric = X7R, p1 = v3v3, p2 = gnd,
    purpose = "VDD bulk")
c8 = Capacitor("C8", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = nrst, p2 = gnd,
    purpose = "reset filter")
r5 = Resistor("R5", value = kohm(1), package = CHIP_0603, p1 = status, p2 = status_led,
    purpose = "LED current, about 1 mA")
d4 = Led("D4", color = GREEN, package = CHIP_0603, a = status_led, k = gnd, purpose = "status")
# The 10-pin Cortex debug connector: VTref, SWDIO, SWCLK and nRESET, no SWO.
j4 = PinHeader("J4", pins = 5, rows = 2, mount = THT, pitch = mm(1.27),
    p1 = v3v3, p2 = swdio, p3 = gnd, p4 = swclk, p5 = gnd, p6 = NotConnected(), p7 = NotConnected(),
    p8 = NotConnected(), p9 = gnd, p10 = nrst, purpose = "SWD")

# --- RS-485 link -----------------------------------------------------------------------
u3 = THVD1450("U3", vcc = v3v3, gnd = gnd, d = tx, r = rx, de = drive, re_n = gnd,
    a = power.data_a, b = power.data_b, purpose = "RS-485 to the station")
c9 = Capacitor("C9", value = nF(100), package = CHIP_0603, voltage = V(16), dielectric = X7R, p1 = v3v3, p2 = gnd,
    purpose = "VCC bypass")
r6 = Resistor("R6", value = ohm(120), package = CHIP_0805, p1 = power.data_a, p2 = power.data_b,
    purpose = "termination: this end of the link")
d5 = CDSOT23_SM712("D5", line1 = power.data_a, line2 = power.data_b, common = gnd, purpose = "bus TVS")
r7 = Resistor("R7", value = Mohm(1), package = CHIP_1206, p1 = power.data_screen, p2 = chassis,
    purpose = "drains the screen to the chassis")
c10 = Capacitor("C10", value = nF(10), package = CHIP_0805, voltage = V(100), dielectric = X7R,
    p1 = power.data_screen, p2 = chassis, purpose = "takes the screen to the chassis at high frequency")

# --- Tanks and contactor -----------------------------------------------------------------
lox_p = LoopInput(name = "LOX-P", loop = Loop420(p = lox.p_p, n = lox.p_n), supply = bus, reading = lox_p_reading,
    logic = v3v3, ground = gnd)
lox_t = RtdInput(name = "LOX-T", rtd = Rtd2Wire(p = lox.t_p, n = lox.t_n), logic = v3v3, ground = gnd,
    sclk = sclk, mosi = mosi, miso = miso, select = lox_t_select, ready = lox_t_ready)
lox_v = CoilOutputs(name = "LOX-V", supply = bus, ground = gnd, enable1 = lox_fill_on, enable2 = lox_vent_on,
    diagnose = diagnose, select = select, sense = lox_v_sense, out1 = lox.fill_out, out2 = lox.vent_out)
ch4_p = LoopInput(name = "CH4-P", loop = Loop420(p = ch4.p_p, n = ch4.p_n), supply = bus, reading = ch4_p_reading,
    logic = v3v3, ground = gnd)
ch4_t = RtdInput(name = "CH4-T", rtd = Rtd2Wire(p = ch4.t_p, n = ch4.t_n), logic = v3v3, ground = gnd,
    sclk = sclk, mosi = mosi, miso = miso, select = ch4_t_select, ready = ch4_t_ready)
ch4_v = CoilOutputs(name = "CH4-V", supply = bus, ground = gnd, enable1 = ch4_fill_on, enable2 = ch4_vent_on,
    diagnose = diagnose, select = select, sense = ch4_v_sense, out1 = ch4.fill_out, out2 = ch4.vent_out)
# The contactor takes one channel. The second is a spare: nothing drives its
# enable, and the pull-down inside the switch holds it off.
k = CoilOutputs(name = "K", supply = bus, ground = gnd, enable1 = contactor_on, enable2 = contactor_spare_on,
    diagnose = diagnose, select = select, sense = contactor_sense, out1 = power.coil_out)

# --- Mounting ---------------------------------------------------------------------------
# Four plated M3 holes bond the chassis net to the box.
h1 = MountingHole("H1", thread = M3, p1 = chassis)
h2 = MountingHole("H2", thread = M3, p1 = chassis)
h3 = MountingHole("H3", thread = M3, p1 = chassis)
h4 = MountingHole("H4", thread = M3, p1 = chassis)

# --- What the schematic frames ------------------------------------------------------------
Function("Bus entry", j3, nt1, f1, d1, d2, r3, r4, c5, tp1,
    doc = """The bus comes in on J3: F1 fuses it, D1 clamps it, D2 blocks it
    reversed; R3 and R4 let U2 measure it. The coil returns meet the bus
    return at NT1.""")
Function("3.3 V supply", u1, c1, c3, d3, l1, r1, r2, c4, tp2, tp3,
    doc = """U1 steps the bus down to 3.3 V for the logic, 0.6 A at most; R1
    and R2 set the output.""")
Function("Microcontroller", u2, c6, c7, c8, r5, d4, j4,
    doc = """U2 runs the board on its internal oscillator; J4 programs it over
    SWD, D4 shows it is running.""")
Function("RS-485 link", u3, c9, r6, d5, r7, c10,
    doc = """U3 talks to the station, half duplex; R6 terminates this end and
    D5 clamps the pair. The screen drains to the chassis through R7 and
    C10.""")
Function("LOX tank", j1, lox_p, lox_t, lox_v,
    doc = """J1 brings the LOX tank's circuits: its pressure loop, its PT100,
    and its fill and vent valves.""")
Function("LCH4 tank", j2, ch4_p, ch4_t, ch4_v,
    doc = """J2 brings the LCH4 tank's circuits: its pressure loop, its PT100,
    and its fill and vent valves.""")
Function("Contactor", k,
    doc = """K closes the battery contactor: its coil is on J3, beside the bus
    it switches.""")
Function("Mounting", h1, h2, h3, h4,
    doc = """Four M3 holes, plated and on the chassis net, hold the board in
    the box.""")

Board(layers = 4)
