load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/generics.star", "Connector")

x10 = io(Rtd2Wire)
rtd = Rtd2Wire("card")
X10 = Connector(name = "X10", ITF = Rtd2Wire, face = x10, back = rtd, gender = "female")
Component(name = "A_RTD", ports = {"1": rtd.p, "2": rtd.n}, aspects = {"part": Part(mpn = "EL3202")})
