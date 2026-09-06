load("//lib/interfaces.star", "Rtd2Wire")
rtd = io("rtd", Rtd2Wire)
well = io("well", Line)
tag = config("tag", str)
View(kind = "Pt100 probe", purpose = "Temperature measurement at the tank well")
Component("TT", pins = {"1": rtd.p, "2": rtd.n, "well": well}, tag = tag,
    part = Part(kind = "Pt100-probe"))
