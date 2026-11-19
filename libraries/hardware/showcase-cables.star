"""Generic actuator cable specification; no manufacturer selected."""
load("@pf/harness.star", "CableType", "Conductor")
# Fine-stranded, as the specification asks of a cable that flexes at a
# valve: a terminal then knows to put a ferrule on each end.
ActuatorCable = CableType("hardware.ActuatorCable4x05",
    conductors = {"1": Conductor("BN", mm2(0.5), stranding = "fine"),
                  "2": Conductor("BU", mm2(0.5), stranding = "fine"),
                  "3": Conductor("BK", mm2(0.5), stranding = "fine"),
                  "4": Conductor("GY", mm2(0.5), stranding = "fine")},
    part = {"kind": "actuator-cable-4x0.5"})
