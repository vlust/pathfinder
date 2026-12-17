"""The station is a system: reached at the cabinet's mains strip and wall
connector, and at the skid's tees. The EtherCAT cord from the cabinet's
wall to the skid's box runs beside the field harness, as long as it."""
load("//lib/ethernet.star", "ZK1090_3161")

ZK1090_3161("WE2", skid.ethercat, cab.ethercat, length = mm(12000))

# The moulded socket on the skid end of CAB-1's power cable.
land(cab.power, skid.power)

bind(mains, cab.mains)
bind(umbilical, cab.umbilical)
bind(fill, skid.fill)
System(name = "STATION")
