"""Beckhoff EL3202: 2-channel RTD input terminal.

A vendor device. The `device()` block is a transcription of the datasheet
(pathfinder.md §5a): the firmware exists, we only describe its contract.
"""

load("//lib/interfaces.star", "Rtd2Wire", "EBus")
load("@pf/quantities.star", "temperature", "celsius", "hz")
load("@pf/transport.star", "ethercat", "pdo", "coe", "fixed_point", "vendor")

inputs   = io("inputs", array(Rtd2Wire, 2))
ebus_in  = io("ebus_in", EBus)
ebus_out = io("ebus_out", EBus)

Component(
    name   = "A",
    prefix = "A",
    part   = Part(mpn = "EL3202", manufacturer = "Beckhoff"),
    pins   = {
        "1": inputs[0].p, "2": inputs[0].n,      # +R1 / -R1
        "5": inputs[1].p, "6": inputs[1].n,      # +R2 / -R2
    },
    backplane = {"in": ebus_in, "out": ebus_out},
)

device(
    kind      = "EL3202",
    revision  = "0x00120000",
    transport = ethercat(),          # address allocated by the chain it sits in
    firmware  = vendor(),
    channels  = [
        channel(
            name      = "ch%d" % i,
            bound_to  = inputs[i],
            direction = "in",
            quantity  = temperature,
            unit      = celsius,
            encoding  = fixed_point("i16", scale = 0.1),
            binding   = pdo("tx", index = 0x6000 + 0x10 * i, sub = 0x11),
            rate      = hz(100),
            config    = {coe(0x8000 + 0x10 * i, 0x19): "2-wire"},   # written at bus start-up
        )
        for i in range(2)
    ],
)
