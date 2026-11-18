"""A small stand with one module from a library: a sensor board read by an
input card on the same two nets.
"""
load("@pf/components.star", "ComponentType")

Board = Module("@fixture/sensor-board.star")
Card = ComponentType("fixture.Card", pins = ["sig", "ret"],
    part = Part(kind = "input card", manufacturer = "Fixture", mpn = "C-1"))

signal = Net("signal")
ret = Net("ret")

Board(name = "B1", signal = signal, ret = ret)
Card("K1", sig = signal, ret = ret)

System(name = "LIB-1")
