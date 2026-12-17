"""Three assemblies. Each pump is serviced in the field. The rail and
the wires from the two pairs of blocks to K2 are built in the cabinet."""
load("@hardware/process.star", "Tube")
load("@pf/colours.star", "WH")
load("@pf/layout.star", "LayoutPolicy", "Panel", "Rail", "Row", "RIGHT")
load("@pf/wiring.star", "WiringPolicy")
load("@hardware/cables.star", "HookupWire")
load("@hardware/phoenix.star", "CD_40X60_CUS", "CLIPFIX_35", "NS_35_7_5_PERF")

def control():
    Panel(
        Rail(Row(coupler, inputs, endcap, ends = RIGHT)),
        Rail(Row(feed.pressure.positive, feed.pressure.negative,
                 drain.pressure.positive, drain.pressure.negative)))
    Cabinet(layout = LayoutPolicy(rail = NS_35_7_5_PERF, duct = CD_40X60_CUS, end = CLIPFIX_35),
        wiring = WiringPolicy(conductor = HookupWire, default_gauge = mm2(0.5), default_colour = WH))

def skid(pump):
    Tube("L1", pump.isolation.b, pump.pressure.sensor.process, length = mm(250), pn = bar(40))
    Skid()

Location("CAB", control)
Location("SKID-1", lambda: skid(feed), feed.isolation, feed.pressure.sensor)
Location("SKID-2", lambda: skid(drain), drain.isolation, drain.pressure.sensor)
System()
