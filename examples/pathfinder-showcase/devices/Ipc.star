"""Beckhoff C6015 industrial PC: EtherCAT master, CAN master, and a runtime.

`runtime` is what lets software-only modules have an address in the same
device space as physical ones (pathfinder.md §6). `host("plc-1")` elsewhere
resolves to this component.
"""

load("//lib/interfaces.star", "Supply24V", "Can", "EBus")
load("@pf/quantities.star", "ms")
load("@pf/transport.star", "ethercat_master", "canopen_master", "runtime")

supply = io("supply", Supply24V)
can    = io("can", Can)
ec     = io("ec", EBus)             # to the EK1100 coupler
host   = config("host", str)

Component(
    name  = "PLC",
    prefix = "PLC",
    part  = Part(mpn = "C6015-0010", manufacturer = "Beckhoff"),
    pins  = {"X101.1": supply.p, "X101.2": supply.n, "X201.CANH": can.h, "X201.CANL": can.l},
    masters = [
        ethercat_master(port = ec, cycle = ms(1)),
        canopen_master(port = can, bitrate = 500000),
    ],
    runtime = runtime(id = host, cycle = ms(10), os = "linux-rt"),
)
