"""Generic actuator cable specification; no manufacturer selected."""
load("@pf/harness.star", "CableType", "Core")
ActuatorCable = CableType("hardware.ActuatorCable4x05",
    cores = {"1": Core("BN", mm2(0.5)), "2": Core("BU", mm2(0.5)),
             "3": Core("BK", mm2(0.5)), "4": Core("GY", mm2(0.5))},
    part = {"kind": "actuator-cable-4x0.5"})
