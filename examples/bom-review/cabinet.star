"""One multi-domain valve, repeated contacts and a nested harness's materials."""
load("@hardware/electrical.star", "TestConnector4")
count = config("count", int)
Materials = Module("materials.star")

def contacts():
    for n in range(count):
        TestConnector4("X%d" % (n + 1))

contacts()
Component("V1", pins = {"coil": Net("coil"), "in": Line("supply"), "out": Line("outlet")},
    part = Part(kind = "solenoid-valve", specification = "Generic dual-domain valve"), tag = "FV-101")
Component("FLOW", pins = {"in": Line("sensor_in")}, part = Part(kind = "flow-sensor"))
Component("BOLT", pins = {}, part = Part(kind = "bolt", specification = "M6"))
Materials(name = "W-1", count = count)
Cabinet()
