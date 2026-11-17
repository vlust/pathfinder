"""Generic actuator cable specification; no manufacturer selected."""
load("@pf/harness.star", "CableType", "Conductor")
ActuatorCable = CableType("hardware.ActuatorCable4x05",
    conductors = {"1": Conductor("BN", mm2(0.5)), "2": Conductor("BU", mm2(0.5)),
             "3": Conductor("BK", mm2(0.5)), "4": Conductor("GY", mm2(0.5))},
    part = {"kind": "actuator-cable-4x0.5"})
