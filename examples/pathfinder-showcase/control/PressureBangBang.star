"""Bang-bang tank pressurisation. One module, hardware and software, one boundary.

Inside: the tagged fill valve, the short cable that feeds it, and the control
law. Outside: the valve's two fluid ports, one consumed DO pair, one consumed
signal, and a device that publishes `setpoint`, `hysteresis`, `enable`,
`state` and `cmd` like any other device does (pathfinder.md §6).

The raw DO channel underneath stays visible in the telemetry mapping; it is
marked as *owned* by this module, so an HMI can fold it and a supervisor can
refuse manual writes to it while the loop is enabled.
"""

load("//lib/interfaces.star", "DigitalOut24V")
load("@pf/quantities.star", "pressure", "bar", "boolean", "enum", "mm", "hz")
load("@pf/transport.star", "xtce", "host")

SolenoidValve = Module("//parts/SolenoidValve.star")
Cable         = Module("//lib/Cable.star")

a       = io("a", Line)                        # fluidic: the valve's inlet, exposed
b       = io("b", Line)                        # fluidic: the valve's outlet, exposed
do      = io("do", DigitalOut24V)              # electrical: a card output, already relayed and harnessed
pv      = io("pv", Signal(pressure))           # software: the process value, consumed as a signal
tag     = config("tag", str)
runtime = config("runtime", Host, default = host("plc-1"))
cable_length = config("cable_length", mm, default = mm(2000))

valve = SolenoidValve(name = "FV", tag = tag, a = a, b = b)
Cable(name = "W", ITF = DigitalOut24V, A = do, B = valve.coil, length = cable_length)   # gauge from the interface

device(
    kind      = "PressureBangBang",
    revision  = "1",
    runtime   = runtime,
    transport = xtce(),
    subject   = valve,                          # what the unbound channels are about
    channels  = [
        channel("setpoint",   direction = "in",  quantity = pressure, unit = bar, persist = True, default = bar(25)),
        channel("hysteresis", direction = "in",  quantity = pressure, unit = bar, persist = True, default = bar(1)),
        channel("enable",     direction = "in",  quantity = boolean, default = False),
        channel("state",      direction = "out", quantity = enum("off", "filling", "holding", "fault"), rate = hz(10)),
        channel("cmd",        direction = "out", quantity = boolean, implements = do),   # what it drives
    ],
    consumes  = [pv],
    behaviour = "./bangbang.rs",
)
