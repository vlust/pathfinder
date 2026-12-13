"""The station is a system: reached at the cabinet's mains strip and wall
connector, and at the skid's tees. The EtherCAT cord from the cabinet's
wall to the skid's box runs beside the field harness, as long as it."""
load("//lib/ethernet.star", "ZK1090_3161")

ZK1090_3161("WE2", skid.a1.x40, cab.x12.outside, length = mm(12000))

# The moulded socket on the skid end of CAB-1's power cable.
land(cab.w304.a1, skid.w304_s.back1)
land(cab.w304.a2, skid.w304_s.back2)
land(cab.w304.a3, skid.w304_s.back3)
land(cab.w304.a4, skid.w304_s.back4)
land(cab.w304.a5, skid.w304_s.back5)

expose(cab, skid)
System(name = "STATION")
