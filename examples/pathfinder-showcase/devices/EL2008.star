"""Beckhoff EL2008: 8-channel 24 V digital output, 0.5 A per channel."""

load("//lib/interfaces.star", "DigitalOut24V", "Supply24V", "EBus")
load("@pf/quantities.star", "boolean", "A", "hz")
load("@pf/transport.star", "ethercat", "pdo", "bit", "vendor")

outputs  = io("outputs", array(DigitalOut24V, 8))
supply   = io("supply", Supply24V)      # the 24 V the outputs switch comes from the power contacts
ebus_in  = io("ebus_in", EBus)
ebus_out = io("ebus_out", EBus)

Component(
    name   = "A",
    prefix = "A",
    part   = Part(mpn = "EL2008", manufacturer = "Beckhoff"),
    pins   = {str(i + 1): outputs[i].out for i in range(8)},
    power_contacts = {"+": supply.p, "-": supply.n},
    # Every output's return is the terminal's 0 V. Declared, not assumed.
    segments = [segment(outputs[i].ret, supply.n, kind = "internal") for i in range(8)],
    ratings = {"per_channel": A(0.5)},
    backplane = {"in": ebus_in, "out": ebus_out},
)

device(
    kind      = "EL2008",
    revision  = "0x00100000",
    transport = ethercat(),
    firmware  = vendor(),
    channels  = [
        channel(
            name      = "ch%d" % i,
            bound_to  = outputs[i],
            direction = "out",       # a command *from* software's point of view is an output
            quantity  = boolean,
            encoding  = bit(),
            binding   = pdo("rx", index = 0x7000 + 0x10 * i, sub = 0x01),
            rate      = hz(1000),
        )
        for i in range(8)
    ],
)
