"""VDB: 4-channel solenoid driver with coil current monitoring, on CANopen.

Our own hardware *and* our own firmware. This one file is read in two
directions (pathfinder.md §5a):

  - Pathfinder reads it as a PCB inside the cabinet: a component with pins,
    footprints, a layout, a BOM line.
  - The firmware build reads the `device()` block as its HAL: the channel
    table, the encode/decode, the CANopen object dictionary are *generated*
    into `firmware/` (see generated/vdb/hal.rs).

The continuous electrical graph does not stop at the board edge. A trace
from `VV-202.cmd` ends at the MCU pin that drives it.
"""

load("//lib/interfaces.star", "Can", "Supply24V", "DigitalOut24V", "M12A4")
load("@pf/quantities.star", "boolean", "current", "voltage", "mA", "V", "hz", "A")
load("@pf/transport.star", "canopen", "od", "fixed_point", "bit", "generated")

supply  = io("supply", Supply24V)
can     = io("can", Can)
outputs = io("outputs", array(DigitalOut24V, 4))
node_id = config("node_id", int, checks = lambda n: 1 <= n <= 127)

# ------------------------------------------------------------- the board --

Stm32    = Module("./parts/STM32G474RE.star")
Tja1051  = Module("./parts/TJA1051.star")
Bts7002  = Module("./parts/BTS7002.star")        # high-side switch with current sense
Buck     = Module("./parts/LMR36015.star")
NetTie   = Module("@pf/generics/NetTie.star")
Connector = Module("@pf/generics/Connector.star")

vdd = Power("3V3")
gnd = Ground("GND")

Buck(name = "U4", vin = supply.p, gnd = gnd, vout = vdd)
NetTie(name = "NT1", a = supply.n, b = gnd)      # supply return and board ground: one node, on purpose

mcu  = Stm32(name = "U1", vdd = vdd, gnd = gnd)
xcvr = Tja1051(name = "U2", vdd = vdd, gnd = gnd, txd = mcu.PB9, rxd = mcu.PB8, can = can)

drivers = [
    Bts7002(
        name = "U1%d" % i,
        vs   = supply.p,
        gnd  = gnd,
        in_  = mcu.pin("PA%d" % i),          # digital command
        is_  = mcu.pin("PC%d" % i),          # current sense, ADC
        out  = outputs[i].out,
    )
    for i in range(4)
]
for i in range(4):
    NetTie(name = "NT1%d" % i, a = outputs[i].ret, b = gnd)

# Board connectors. J1 carries power and CAN, J2 the four outputs.
j1 = Connector(name = "J1", ITF = M12A4, gender = "male", part = Part(mpn = "M12A-4-PM", manufacturer = "Phoenix Contact"),
               back = M12A4(c1 = supply.p, c2 = can.h, c3 = supply.n, c4 = can.l))
j2 = Connector(name = "J2", ITF = interface(**{"c%d" % k: Net for k in range(1, 9)}), gender = "male",
               part = Part(mpn = "MC 1,5/8-G-3,81", manufacturer = "Phoenix Contact"),
               back = {"c%d" % (2 * i + 1): outputs[i].out for i in range(4)}
                    | {"c%d" % (2 * i + 2): outputs[i].ret for i in range(4)})

Board(name = "VDB", layers = 4, layout_path = "./layout/", outer_copper_weight = "2oz")

# ------------------------------------------------------------ the device --

device(
    kind      = "VDB",
    revision  = "B",
    transport = canopen(node_id = node_id),
    firmware  = generated(target = "//devices/ValveDriverBoard/firmware", hal = "src/hal.rs"),
    channels  =
        [
            channel(
                name      = "out%d" % i,
                bound_to  = outputs[i],
                direction = "out",
                quantity  = boolean,
                encoding  = bit(),
                binding   = od(index = 0x6200, sub = 1, bit = i),      # rx PDO 1
                rate      = hz(1000),
                # For the generated firmware: which MCU pin implements this channel.
                implements = drivers[i].in_,
            )
            for i in range(4)
        ] + [
            channel(
                name      = "cur%d" % i,
                bound_to  = outputs[i],
                direction = "in",
                quantity  = current,
                unit      = mA,
                encoding  = fixed_point("u16", scale = 1.0),
                binding   = od(index = 0x6401, sub = i + 1),          # tx PDO 1
                rate      = hz(100),
                implements = drivers[i].is_,
            )
            for i in range(4)
        ] + [
            channel(
                name      = "vbus",
                direction = "in",
                quantity  = voltage,
                unit      = V,
                encoding  = fixed_point("u16", scale = 0.01),
                binding   = od(index = 0x6402, sub = 1),
                rate      = hz(10),
                untagged  = True,        # cabinet supply monitoring: real, and not about any tag
                implements = mcu.pin("PC7"),
            ),
        ],
)
