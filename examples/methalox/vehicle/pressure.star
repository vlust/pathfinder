"""Tank pressure from the transmitter's receptacle to the avionics wall."""
load("@hardware/druck.star", "UNIK5000F_PTX_L")
load("@hardware/interfaces.star", "Loop420")

tag = config(str)
purpose = config(str)
tap = io(Line)
loop = io(Loop420)
shell = io(Net)
at_box = io(Loop420)
Presentation(kind = "Pressure measurement", draw = FRAME)
sensor = UNIK5000F_PTX_L("PT-" + tag, process = tap, loop = loop, shell = shell, tag = "PT-" + tag,
    purpose = "%s tank pressure" % purpose)
