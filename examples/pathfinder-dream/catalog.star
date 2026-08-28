"""Reusable component definitions in Starlark-shaped exploratory syntax."""

load("@pathfinder//core:defs.star", "component", "interface", "module")
load("@pathfinder//core:software.star", "channel", "coe", "pdo_bit")
load("@pathfinder//types:electrical.star", "bool_type", "conductor", "dry_contact", "switched_power")
load("@pathfinder//types:process.star", "temperature_measurement")
load("@pathfinder//types:units.star", "celsius", "volts")

Rtd2Wire = interface(
    name = "Rtd2Wire",
    ports = {"positive": conductor(), "negative": conductor()},
)

DigitalOutput24V = interface(
    name = "DigitalOutput24V",
    ports = {
        "output": switched_power(voltage = volts(24)),
        "return": conductor(reference = volts(0)),
    },
)

def Pt100Probe(tag):
    return component(
        kind = "Pt100Probe",
        tag = tag,
        interfaces = {
            "process": temperature_measurement(medium = "fluid"),
            "rtd": Rtd2Wire,
        },
        software_endpoint = {
            "kind": "measurement",
            "value_type": celsius(),
            "interface": "rtd",
        },
    )

def ProcessPipe(tag, medium):
    return component(kind = "ProcessPipe", tag = tag, properties = {"medium": medium})

def Terminal(refdes, count):
    return component(
        kind = "TerminalStrip",
        refdes = refdes,
        arrays = {"pins": [conductor()] * count},
    )

def Cable(id, conductors, gauge):
    return component(
        kind = "Cable",
        id = id,
        interfaces = {
            "end_a": [conductor()] * conductors,
            "end_b": [conductor()] * conductors,
        },
        properties = {"gauge": gauge},
        internal_connections = [
            ("end_a[%d]" % i, "end_b[%d]" % i)
            for i in range(conductors)
        ],
    )

def BeckhoffEL3202(refdes, address):
    return module(
        kind = "BeckhoffEL3202",
        refdes = refdes,
        address = address,
        interfaces = {"inputs": [Rtd2Wire] * 2},
        channels = [
            channel(
                interface = "inputs[%d]" % i,
                direction = "input",
                value_type = celsius(),
                register = coe(index = 0x6000 + i * 0x10, subindex = 0x11),
                encoding = {"storage": "i16", "scale": 0.1},
            )
            for i in range(2)
        ],
    )

def BeckhoffEL2008(refdes, address):
    return module(
        kind = "BeckhoffEL2008",
        refdes = refdes,
        address = address,
        interfaces = {"outputs": [DigitalOutput24V] * 8},
        channels = [
            channel(
                interface = "outputs[%d]" % i,
                direction = "output",
                value_type = bool_type(),
                register = pdo_bit(i),
            )
            for i in range(8)
        ],
    )

def Relay24V(refdes):
    return component(
        kind = "Relay24V",
        refdes = refdes,
        interfaces = {"coil": DigitalOutput24V, "contact": dry_contact()},
        behaviors = ["contact.closed follows coil.energized"],
    )

def Battery(tag):
    return component(
        kind = "Battery",
        tag = tag,
        interfaces = {"switching": dry_contact()},
        software_endpoint = {
            "name": "enable",
            "kind": "command",
            "value_type": bool_type(),
            "interface": "switching",
        },
    )
