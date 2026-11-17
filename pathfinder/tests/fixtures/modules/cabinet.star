load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/assembly.star", "Cabinet")
load("@pf/generics.star", "Connector")

x10 = io("x10", Rtd2Wire)
rtd = Rtd2Wire("card")
Connector(name = "X10", ITF = Rtd2Wire, face = x10, back = rtd, gender = "female")
Component(name = "A_RTD", ports = {"1": rtd.p, "2": rtd.n}, aspects = {"part": Part(mpn = "EL3202")})
Cabinet(enclosure = Part(mpn = "demo-enclosure"))
