"""Reusable generic enclosure and frame specifications."""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "ENCLOSURE")
CabinetEnclosure = ComponentType("hardware.CabinetEnclosure", parent = ENCLOSURE)
JunctionEnclosure = ComponentType("hardware.JunctionEnclosure", parent = ENCLOSURE)
Frame = ComponentType("hardware.Frame", parent = ENCLOSURE)
