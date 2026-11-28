"""The machine through every conductor of its copper, and its emergency
stop through the cabinet's wiring.

With the electrical domain simulated as wired (RESISTIVE), each 4-20 mA
signal runs from its sensor through the machine harness, the bulkhead, the
trunk and the cabinet's wall receptacle to its input terminal, every
conductor its resistance; each ±10 V command the other way to a valve's
amplifier, and the valves' 24 V the same way, behind the emergency stop.

1. The sensors read through about 12 m of 22 AWG what they read without
   it: a current loop does not care for its wire's resistance, so ZT-1
   reads C-1's stroke to a tenth of a millimetre.
2. The pump builds pressure and the boom loop moves C-1 by 40 mm.
3. The emergency stop, pressed with the boom loop still running and its
   setpoint moved: the contact opens the valves' 24 V and the EtherCAT
   outputs' segment. YV-1's amplifier loses its supply and its spool
   centres although its command asks it to open, so the boom does not
   move; the run output loses its power, DI 0 falls and the drive ramps
   the pump down; K2 reads the stop. Nothing of this is the sequence's:
   it is the wiring's.

The run is short: a step at this depth costs Rumoca tens of milliseconds,
slower than real time.
"""

def sequence():
    wait(s(0.5))
    # move.star, without the copper, reads 203.51 mm here.
    expect(within("ZT-1", mm(203.41), mm(203.61)),
        "ZT-1 reads C-1's stroke through the harness as without it, its loop current unchanged by the copper")
    expect(within("ZT-3", deg(24.8), deg(25.2)), "ZT-3 reads J1's 10° through the harness")
    expect(equal("S1", True), "the emergency stop reads released, through its wiring")

    mark("pressure and a move")
    set("U1.run", True)
    set(loop("pressure").enable, True)
    until(above("PT-1", bar(95)), timeout = s(5))
    set(loop("boom").enable, True)
    set(loop("boom").setpoint, mm(240))
    until(within("ZT-1", mm(237.5), mm(242.5)), timeout = s(6))

    mark("emergency stop, the loops left running")
    set(world("S1").closed, False)
    set(loop("boom").setpoint, mm(280))
    wait(s(0.5))
    expect(equal("S1", False), "K2 reads the stop")
    expect(below(truth("U1").f, Hz(1)), "the drive has lost its run and stopped the pump")
    expect(within(truth("YV-1").x, -0.01, 0.01), "YV-1's spool is centred: its amplifier has no supply")
    expect(above(loop("boom").output, 0.05), "although the boom loop commands it open")
    hold(within("ZT-1", mm(236.5), mm(243.5)), s(1), "and the boom stays where it was")

def make_safe():
    set(loop("boom").enable, False)
    set(loop("pressure").enable, False)
    set("U1.run", False)
    set(world("S1").closed, True)

experiment(
    plant = "../plant.star",
    control = "../control.star",
    electrical = RESISTIVE,
    record = SIGNALS,
    sequence = sequence,
    always = make_safe,
)
