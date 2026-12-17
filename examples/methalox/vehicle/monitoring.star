"""Tank instrumentation. The harness and the box are shared between tanks.
Each input sees only the two cavities it uses at the avionics wall.
"""
load("@hardware/interfaces.star", "Loop420", "Rtd2Wire")

Pressure = Module("pressure.star")
Temperature = Module("temperature.star")
tag = config(str)
purpose = config(str)
tap = io(Line)
well = io(Line)
loop = io(Loop420)
rtd = io(Rtd2Wire)
pt_shell = io(Net)
tt_shell = io(Net)
pressure_input = io(Loop420)
temperature_input = io(Rtd2Wire)
Presentation(kind = "Tank instrumentation", draw = FRAME)
pressure = Pressure("Pressure", tag = tag, purpose = purpose, tap = tap, loop = loop, shell = pt_shell,
    at_box = pressure_input)
temperature = Temperature("Temperature", tag = tag, purpose = purpose, well = well, rtd = rtd, shell = tt_shell,
    at_box = temperature_input)
