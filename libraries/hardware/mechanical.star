"""Reusable generic enclosure and frame specifications."""
load("@pf/components.star", "ComponentType")
CabinetEnclosure = ComponentType("hardware.CabinetEnclosure", pins = {}, part = Part(kind = "cabinet-enclosure"))
JunctionEnclosure = ComponentType("hardware.JunctionEnclosure", pins = {}, part = Part(kind = "junction-box"))
Frame = ComponentType("hardware.Frame", pins = {}, part = Part(kind = "stand-frame"))
