"""Reusable generic enclosure and frame specifications."""
load("@pf/components.star", "ComponentType")
CabinetEnclosure = ComponentType("hardware.CabinetEnclosure", part = Part(kind = "cabinet-enclosure"))
JunctionEnclosure = ComponentType("hardware.JunctionEnclosure", part = Part(kind = "junction-box"))
Frame = ComponentType("hardware.Frame", part = Part(kind = "stand-frame"))
