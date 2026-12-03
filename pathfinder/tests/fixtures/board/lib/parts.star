"""The parts of the board fixture, each with the pad numbers of its footprint
as its markings."""
load("@pf/components.star", "ComponentType")

Resistor = ComponentType("board.Resistor", pins = ["1", "2"])
Capacitor = ComponentType("board.Capacitor", pins = ["1", "2"])
Led = ComponentType("board.Led", pins = {"k": "1", "a": "2"})
Header = ComponentType("board.Header", pins = ["1", "2"])
Transceiver = ComponentType("board.Transceiver",
    pins = {"ro": "1", "re": "2", "de": "3", "di": "4", "gnd": "5", "a": "6", "b": "7", "vcc": "8"})
