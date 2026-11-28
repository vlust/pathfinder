"""A hydraulic arm, its power unit and its control cabinet: one machine a
bench could build from its documents.

    MAINS ── CAB-1 control cabinet ── W-T1 trunk, D38999 ── MACHINE bulkhead
                   └── W-M1 motor cable ──────────────────── HPU-1 motor M-1

The motor cable is a cable of the system's, not a harness: no connector at
either end, it enters the cabinet and the motor's terminal box each through
an EMC gland that clamps its braid all round, which is how a converter's
motor cable is earthed at both ends. A gland is a part of its wall, not a
connection, so the two screen ends are stated free: the clamping is the
cabinet's SKINTOP MS-SC-M 20 and, at the motor, an M32 EMC gland no library
here types yet. No mil-spec connector on it: the motor's terminal box is
its data sheet's termination, and the owner's mil spec is for the signals.

ARM-1 is a boom and a stick on a pedestal, moved by two cylinders whose
measuring systems report their strokes, with an angle sensor on the boom's
pivot and a pressure transmitter at each cylinder. HPU-1 is a 4 kW motor
on a frequency converter turning a gear pump, and a manifold with the two
proportional valves. CAB-1 holds the drive and a Beckhoff EtherCAT block
that reads every sensor and commands every valve; the loops it runs are in
`control.star` beside this sheet.

The cabinet is industrial; the machine is mil spec, every signal on it
through D38999 connectors and M22759 and M27500 wire to the devices' own
connectors.
"""
load("@hardware/electrical.star", "MainsFeed3")
load("@hardware/lapp.star", "OLFLEX_CLASSIC_110_CY_4G1_5")
load("//lib/interfaces.star", "Ac400", "MotorLeads", "Sensors", "Valves")

ControlCabinet = Module("cabinet/cabinet.star")
Trunk = Module("harness/trunk.star")
Machine = Module("machine.star")

mains = Ac400("mains")
MainsFeed3("MAINS", tag = "MAINS", L1 = mains.L1, L2 = mains.L2, L3 = mains.L3, PE = mains.PE,
    purpose = "3 x 400 V, 25 A gG upstream")

# The trunk's circuits at each of its ends, and the motor cable's.
at_cabinet_valves = Valves("valves.cabinet")
at_cabinet_sensors = Sensors("sensors.cabinet")
at_machine_valves = Valves("valves.machine")
at_machine_sensors = Sensors("sensors.machine")

# --- The motor cable: 9 m along the floor duct, beside the trunk; cores 1, 2
# and 3 on U, V and W, green-yellow on PE.
w_m1 = OLFLEX_CLASSIC_110_CY_4G1_5("W-M1", length = mm(9000))
NotConnected(w_m1.aS)
NotConnected(w_m1.bS)

ControlCabinet(name = "CAB-1", mains = mains,
    motor = MotorLeads(u = w_m1.a1, v = w_m1.a2, w = w_m1.a3, pe = w_m1.aPE),
    valves = at_cabinet_valves, sensors = at_cabinet_sensors)
Trunk(name = "W-T1", cabinet_valves = at_cabinet_valves, cabinet_sensors = at_cabinet_sensors,
    machine_valves = at_machine_valves, machine_sensors = at_machine_sensors)
Machine(name = "MACHINE", motor = MotorLeads(u = w_m1.b1, v = w_m1.b2, w = w_m1.b3, pe = w_m1.bPE), valves = at_machine_valves, sensors = at_machine_sensors)

System(name = "HYDRAULIC-ARM")
