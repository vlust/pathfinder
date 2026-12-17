"""Tank temperature from the RTD's receptacle to the avionics wall."""
load("@hardware/cpi.star", "TS1000_PT100")
load("@hardware/interfaces.star", "Rtd2Wire")

tag = config(str)
purpose = config(str)
well = io(Line)
rtd = io(Rtd2Wire)
shell = io(Net)
at_box = io(Rtd2Wire)
Presentation(kind = "Temperature measurement", draw = FRAME)
sensor = TS1000_PT100("TT-" + tag, well = well, rtd = rtd, shell = shell, tag = "TT-" + tag,
    purpose = "%s tank temperature" % purpose)
