load("//lib/interfaces.star", "Rtd2Wire")
rtd = io("rtd", Rtd2Wire)
tag = config("tag", str)
Component(name = "TT", pins = {"1": rtd.p, "2": rtd.n}, tag = tag, part = Part(kind = "Pt100"))
