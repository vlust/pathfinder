load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/generics.star", "Connector")

x1 = io(Rtd2Wire)
rtd = io(Rtd2Wire)
X1 = Connector(name = "X1", ITF = Rtd2Wire, face = x1, back = rtd, gender = "female")
