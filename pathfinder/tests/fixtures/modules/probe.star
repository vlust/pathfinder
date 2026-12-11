load("//lib/interfaces.star", "Rtd2Wire")
load("@pf/components.star", "ComponentType"); load("@pf/generics.star", "SENSOR")
load("@pf/specs.star", "Landing", "UNLIMITED")
rtd = io(Rtd2Wire)
tag = config("tag", str)
# Its leads land on two screw points, which is what lets the field cable's
# conductors be stated onto them.
point = Landing(gauge = [(mm2(0.25), mm2(2.5))], insulation = UNLIMITED)
Pt100 = ComponentType("fixture.Pt100", parent = SENSOR, pins = {"p1": "1", "p2": "2"}, landing = {"p1": point, "p2": point},
    part = Part(measures = "temperature"))
tt = Pt100("TT", p1 = rtd.p, p2 = rtd.n, tag = tag)
