"""Beckhoff EL3052: 2-channel 4-20 mA analogue input, single-ended.

Note the channel quantity: *current*, not pressure. The card does not know
what is on the loop. The telemetry mapping composes this encoding with the
`scale` the transmitter declares, and only then does the signal become bar.
"""

load("//lib/interfaces.star", "Loop420", "EBus")
load("@pf/quantities.star", "current", "mA", "hz")
load("@pf/transport.star", "ethercat", "pdo", "linear_code", "vendor")

inputs   = io("inputs", array(Loop420, 2))
ebus_in  = io("ebus_in", EBus)
ebus_out = io("ebus_out", EBus)

Component(
    name   = "A",
    prefix = "A",
    part   = Part(mpn = "EL3052", manufacturer = "Beckhoff"),
    pins   = {"1": inputs[0].p, "2": inputs[0].n, "5": inputs[1].p, "6": inputs[1].n},
    backplane = {"in": ebus_in, "out": ebus_out},
)

device(
    kind      = "EL3052",
    revision  = "0x00110000",
    transport = ethercat(),
    firmware  = vendor(),
    channels  = [
        channel(
            name      = "ch%d" % i,
            bound_to  = inputs[i],
            direction = "in",
            quantity  = current,
            unit      = mA,
            encoding  = linear_code("i16", code = (0, 32767), value = mA(4, 20)),
            binding   = pdo("tx", index = 0x6000 + 0x10 * i, sub = 0x11),
            rate      = hz(100),
        )
        for i in range(2)
    ],
)
