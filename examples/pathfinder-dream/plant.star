"""The complete physical definition of the demo plant.

Only local connections are authored. Pathfinder derives tag-to-channel paths.
"""

load("//:catalog.star", "Battery", "BeckhoffEL2008", "BeckhoffEL3202", "Cable", "ProcessPipe", "Pt100Probe", "Terminal")
load("//:patterns.star", "battery_switching_circuit")
load("@pathfinder//core:design.star", "design")
load("@pathfinder//core:graph.star", "attach", "connect")
load("@pathfinder//types:units.star", "meters", "mm2")
load("@company//routes:cabinet.star", "cabinet_to")

def demo_plant():
    pipe = ProcessPipe(tag = "P-100", medium = "water")
    temperature = Pt100Probe(tag = "T-101")
    attach(temperature.process, pipe.sensor_port(position = meters(2.4)))

    rtd_terminals = Terminal(refdes = "X1", count = 2)
    rtd_cable = Cable(id = "W101", conductors = 2, gauge = mm2(0.5))
    rtd_input = BeckhoffEL3202(refdes = "A3", address = "EK1100/3")

    # These are the only facts connecting T-101 to the I/O module.
    connect(temperature.rtd, rtd_terminals.pins[0:2])
    connect(rtd_terminals.pins[0:2], rtd_cable.end_a)
    connect(rtd_cable.end_b, rtd_input.inputs[0])

    outputs = BeckhoffEL2008(refdes = "A4", address = "EK1100/4")
    battery = Battery(tag = "BAT-1")
    battery_switch = battery_switching_circuit(
        name = "BAT-1 switching",
        battery = battery,
        output = outputs.outputs[3],
        route = cabinet_to("BAT-1"),
    )

    return design(
        name = "DemoPlant",
        components = [
            pipe,
            temperature,
            rtd_terminals,
            rtd_cable,
            rtd_input,
            outputs,
            battery,
            battery_switch,
        ],
        exports = ["hal"],
    )

DEMO_PLANT = demo_plant()
