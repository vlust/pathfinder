"""The station is a system: reached at the cabinet's mains strip and wall
connector, and at the skid's tees. The EtherCAT cord from the cabinet's
wall to the skid's box runs beside the field harness, as long as it."""
load("//lib/ethernet.star", "ZK1090_3161")
load("@pf/harness.star", "Section")

ZK1090_3161("WE2", skid.ethercat, cab.ethercat, length = mm(12000))

# The moulded socket on the skid end of CAB-1's power cable.
land(cab.power, skid.power)

land(w1.b1, skid.field.p)
land(w1.b2, skid.field.n)
land(w1.b3, skid.field2.p)
land(w1.b4, skid.field2.n)

def field_harness():
    Section(x1, w1.b, mm(12000))
    Harness(name = "W-FLD-1")

Location("W-FLD-1", field_harness, x1, w1)
bind(mains, cab.mains)
bind(umbilical, cab.umbilical)
bind(fill, skid.fill)
System(name = "STATION")
