"""Vehicle: two propellant tanks, their valves and instruments, the avionics
and battery boxes, and the harness that joins them. Mil spec throughout:
every connector is a D38999.

    LOX  fill ── FV-101 ── TK-101 ── VV-102 ── vent    PT-101 on N2, TT-101 in the well
    LCH4 fill ── FV-201 ── TK-201 ── VV-202 ── vent    PT-201 on N2, TT-201 in the well

Each device takes its circuit in one argument, on its own receptacle; the
harness's plug meets it there. The umbilical plate is where the station's
umbilical mates: its D38999 receptacle is the harness's, and its two fill
couplings are the plate's; beside it, the structure's ground stud, where the
data link's screen is earthed.

The vehicle is a system of its own: its boxes are bodies, its tanks,
valves and instruments the parts between them, and its Layout is how the
harness and the lines run between them. The battery box is drawn open on
this sheet. The P&ID's flow is stated beside it, vehicle.flow.json; the
lines' tubes are vehicle.layout.star.
"""
load("@hardware/moog.star", "MOOG_54X135")
load("@hardware/electrical.star", "EarthStud")
load("@hardware/process.star", "VentBoundary")
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")
load("//lib/interfaces.star", "BatteryAtBox", "Fill", "PowerAtBox", "TankAtBox", "UmbilicalAtVehicle")
load("//lib/parts.star", "FillCoupling", "PropellantTank")

Harness = Module("harness.star")
AvionicsBox = Module("avionics/avionics.star")
Monitoring = Module("monitoring.star")
BatteryBox = Module("battery.star")

umbilical = io(UmbilicalAtVehicle)
fill = io(Fill)

Presentation(kind = "vehicle")

# --- Circuits ------------------------------------------------------------------------
# At each device, as its own receptacle has them.
pt101 = Loop420("PT-101")
tt101 = Rtd2Wire("TT-101")
fv101 = DigitalOut24V("FV-101")
vv102 = DigitalOut24V("VV-102")
pt201 = Loop420("PT-201")
tt201 = Rtd2Wire("TT-201")
fv201 = DigitalOut24V("FV-201")
vv202 = DigitalOut24V("VV-202")
# The shells the screens are earthed on, device by device.
pt101_shell = Net("PT-101.shell")
tt101_shell = Net("TT-101.shell")
pt201_shell = Net("PT-201.shell")
tt201_shell = Net("TT-201.shell")
# The vehicle's structure, at its ground stud.
structure = Net("structure")
# At the boxes, as their receptacles have them.
lox = TankAtBox("LOX")
ch4 = TankAtBox("LCH4")
power = PowerAtBox("power")
battery = BatteryAtBox("battery")

# --- Lines -----------------------------------------------------------------------------
# Each line by its number; its tube, length and rating are the layout
# sheet's.
l101 = Line("L-101")
l102 = Line("L-102")
l103 = Line("L-103")
l104 = Line("L-104")
l201 = Line("L-201")
l202 = Line("L-202")
l203 = Line("L-203")
l204 = Line("L-204")

# --- Umbilical plate: the fill couplings ------------------------------------------
qd101 = FillCoupling("QD-101", umbilical = fill.lox, vehicle = l101, purpose = "LOX fill")
qd201 = FillCoupling("QD-201", umbilical = fill.ch4, vehicle = l201, purpose = "LCH4 fill")

# --- LOX tank --------------------------------------------------------------------------
tk101 = PropellantTank("TK-101", N1 = l102, N4 = l103, N2 = Line("TK-101.N2"), well1 = Line("TK-101.well"),
    volume_l = 60, purpose = "LOX tank")
fv101_valve = MOOG_54X135("FV-101", a = l101, b = l102, coil = fv101, tag = "FV-101", purpose = "LOX fill valve")
vv102_valve = MOOG_54X135("VV-102", a = l103, b = l104, coil = vv102, tag = "VV-102", purpose = "LOX vent valve")
oxygen = Monitoring("LOX monitoring", tag = "101", purpose = "LOX",
    tap = tk101.N2, well = tk101.well1, loop = pt101, rtd = tt101,
    pt_shell = pt101_shell, tt_shell = tt101_shell,
    pressure_input = Loop420(p = lox.A, n = lox.B), temperature_input = Rtd2Wire(p = lox.C, n = lox.D))
lox_vent = VentBoundary("LOX-VENT", port = l104)

# --- LCH4 tank -------------------------------------------------------------------------
tk201 = PropellantTank("TK-201", N1 = l202, N4 = l203, N2 = Line("TK-201.N2"), well1 = Line("TK-201.well"),
    volume_l = 60, purpose = "LCH4 tank")
fv201_valve = MOOG_54X135("FV-201", a = l201, b = l202, coil = fv201, tag = "FV-201", purpose = "LCH4 fill valve")
vv202_valve = MOOG_54X135("VV-202", a = l203, b = l204, coil = vv202, tag = "VV-202", purpose = "LCH4 vent valve")
fuel = Monitoring("LCH4 monitoring", tag = "201", purpose = "LCH4",
    tap = tk201.N2, well = tk201.well1, loop = pt201, rtd = tt201,
    pt_shell = pt201_shell, tt_shell = tt201_shell,
    pressure_input = Loop420(p = ch4.A, n = ch4.B), temperature_input = Rtd2Wire(p = ch4.C, n = ch4.D))
lch4_vent = VentBoundary("LCH4-VENT", port = l204)

# --- Structure ground ----------------------------------------------------------------
EarthStud("GND-1", PE = structure, purpose = "structure ground at the umbilical plate")

# --- Boxes and harness ---------------------------------------------------------------
avionics = AvionicsBox(name = "AV-1", lox = lox, ch4 = ch4, power = power)
BatteryBox(name = "BAT-1", battery = battery)
harness = Harness(name = "W-VEH-1",
    pt101 = pt101, pt101_shell = pt101_shell, tt101 = tt101, tt101_shell = tt101_shell, fv101 = fv101, vv102 = vv102,
    pt201 = pt201, pt201_shell = pt201_shell, tt201 = tt201, tt201_shell = tt201_shell, fv201 = fv201, vv202 = vv202,
    lox = lox, ch4 = ch4, power = power, battery = battery, umbilical = umbilical, structure = structure)

Show(oxygen, harness, pt101, pt101_shell, tt101, tt101_shell, lox.A, lox.B, lox.C, lox.D)
Show(oxygen, avionics, lox.A, lox.B, lox.C, lox.D)

Show(fuel, harness, pt201, pt201_shell, tt201, tt201_shell, ch4.A, ch4.B, ch4.C, ch4.D)
Show(fuel, avionics, ch4.A, ch4.B, ch4.C, ch4.D)
