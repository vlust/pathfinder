"""Tank instrumentation. Each tank uses one shared plug at the box.
Each input sees only the two cavities it uses at the avionics wall.
"""
load("@hardware/interfaces.star", "Loop420", "Rtd2Wire")

Pressure = Module("pressure.star")
Temperature = Module("temperature.star")
tag = config(str)
purpose = config(str)
tap = io(Line)
well = io(Line)
first_plug = config(int)
first_wire = config(int)
cut = config(mm, default = mm(0))
pressure_pair = io(Loop420)
temperature_pair = io(Rtd2Wire)
pressure_input = io(Loop420)
temperature_input = io(Rtd2Wire)
Presentation(kind = "Tank instrumentation", draw = FRAME)
pressure = Pressure("Pressure", tag = tag, purpose = purpose, tap = tap,
    plug_number = first_plug, wire_number = first_wire, cut = cut, pair = pressure_pair,
    at_box = pressure_input)
temperature = Temperature("Temperature", tag = tag, purpose = purpose, well = well,
    plug_number = first_plug + 1, wire_number = first_wire + 1, pair = temperature_pair,
    at_box = temperature_input)
