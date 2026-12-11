"""A small stand with one module from a library: a sensor board read by an
input card on the same two nets.
"""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "IO_MODULE")

Board = Module("@fixture/sensor-board.star")
Card = ComponentType("fixture.Card", parent = IO_MODULE, pins = ["sig", "ret"],
    part = Part(manufacturer = "Fixture", mpn = "C-1"))

signal = Net("signal")
ret = Net("ret")

Board(name = "B1", signal = signal, ret = ret)
Card("K1", sig = signal, ret = ret)
