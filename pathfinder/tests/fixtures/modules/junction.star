load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/assembly.star", "Cabinet")
Connector = Module("@pf/generics/Connector.star")

x1 = io("x1", Rtd2Wire)
rtd = io("rtd", Rtd2Wire)
Connector(name = "X1", ITF = Rtd2Wire, face = x1, back = rtd, gender = "female")
Cabinet(enclosure = Part(kind = "junction-box"))
