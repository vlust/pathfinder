"""The station is a system: reached at the cabinet's mains strip and wall
connector, and at the skid's tees. The EtherCAT cord from the cabinet's
wall to the skid's box runs beside the field harness, as long as it."""
load("//lib/ethernet.star", "ZK1090_3161")

ZK1090_3161("WE2", skid.a1.x40, cab.x12.outside, length = mm(12000))

expose(cab, skid)
System(name = "STATION")
