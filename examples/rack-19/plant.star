"""A test bench fed from mains, with its instruments in one 19-inch rack.

RACK-19's elevation is in rack.layout.star, which names the unit each thing
takes and no millimetre; its findings say how each unit, the panel's rail
and the shelf's stacks fit, and how long each wire is. This sheet says what
the bench is; plant.layout.star says it is one system.
"""
load("//interfaces.star", "Ac230")
load("@hardware/electrical.star", "MainsFeed")

RackModule = Module("rack.star")

mains = Ac230("mains")
MainsFeed("MAINS", tag = "MAINS", L = mains.L, N = mains.N, PE = mains.PE)

RackModule(name = "RACK-19", mains = mains)
