"""Moog cryogenic poppet valves, as Moog's datasheet (form 500-1359, 2022)
states them.

Model 54X135 is a liquid oxygen isolation valve, pneumatically operated by
helium or nitrogen through a 28 VDC solenoid pilot: pull-in 0.4 A, drop-out
0.04 A, -320 to 160 °F, MEOP 2000 psig gas and 500 psig cryogenic fluid.
The datasheet states no electrical connector and names no methane service.
The type here is ordered with a D38999 shell 9, 9-98 receptacle with pins,
keyed B so that no sensor's plug fits it, the coil on A and B; that order
is this library's, not the datasheet's, and says so in its part.
"""
load("@pf/components.star", "ComponentType", "Signal")
load("@hardware/interfaces.star", "DigitalOut24V")
load("@hardware/d38999.star", "A_9_98", "CLASS_F", "KEY_B", "PINS", "WALL_MOUNT", "device_face")
load("@pf/symbols.star", "SolenoidValve", "Coil")
load("@pf/generics.star", "SOLENOID_VALVE")
load("@pf/ratings.star", "DC")

_DATASHEET = "https://www.moog.com/content/dam/moog/literature/sdg/space/propulsion/moog-cryogenic-poppet-valves-datasheet.pdf"
_FACE = device_face(WALL_MOUNT, A_9_98, PINS, KEY_B, cls = CLASS_F)

"""Model 54X135 LOx isolation valve, 28 VDC pilot, ordered with a D38999
9-98 receptacle keyed B, the coil on A and B."""
MOOG_54X135 = ComponentType("moog.54X135", parent = SOLENOID_VALVE,
    pins = _FACE["pins"] | {"coil": Signal(DigitalOut24V, out = "face.A", ret = "face.B",
        doc = "the 28 VDC pilot solenoid, on the pins this library orders")},
    ports = ["a", "b"],
    mating = _FACE["mating"], representations = _FACE["representations"],
    symbol = {"fluidic": SolenoidValve, "electrical": Coil},
    part = Part(manufacturer = "Moog", model = "54X135", medium = "liquid oxygen",
        coil = [DC(voltage = V(28))], coil_pull_in = [DC(voltage = V(28), current = A(0.4))], connector = _FACE["connector"],
        ordered = "connector, arrangement and pinout chosen by this library; the datasheet states none",
        datasheet = _DATASHEET),
    datasheet = _DATASHEET,
    doc = """Cryogenic poppet isolation valve for liquid oxygen, pneumatically operated, 28 VDC pilot.

    Its seat joins nothing in the design: a trace along the line stops at
    it, and that it opens is a state. The datasheet names liquid oxygen
    only; on a methane line its service is an open question.
    """)
