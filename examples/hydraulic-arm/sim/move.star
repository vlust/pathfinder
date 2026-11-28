"""The machine's acceptance run, headless: it holds, builds pressure, moves
to a pose, relieves, and stops on its emergency stop.

Fluidics and mechanics in full, the electrical domain as signals (OFF):
every channel reads and drives its part's variable directly. What an
operator would see is what it checks: the sensors' readings, against what
the arm's sheet calculates by hand.

1. Before the pump runs, the arm holds its drawn pose on the oil shut in
   its cylinders: ZT-1 203.6 mm, ZT-2 140.5 mm, ZT-3 25.0° (J1 at 10°,
   taught at -15°), PT-11 22.0 bar and PT-21 10.5 bar, the hand
   calculation's load less the seals' friction.
2. The drive runs and the pressure loop brings PT-1 to 100 bar.
3. The boom and stick loops move C-1 to 300 mm and C-2 to 100 mm and hold
   them within 2.5 mm. ZT-3 then reads 35.7° (J1 20.7°, the stroke's angle
   by the geometry), and C-1 carries 8210 N, the hand calculation at that
   pose, within its seal friction.
4. The emergency stop: pressed, its input reads it and the controller
   takes its loops to manual and the drive's run away; the pump stops and
   the arm stays where it is. At this depth the contact's wiring is not
   simulated, so what it cuts by itself, the valves' supply and the
   outputs' segment, is `wired.star`'s to show.
5. With the loops off and the pump at full speed, C-1 is driven into its
   end stop: PT-1 rises to RV-1's 140 bar and the relief holds it there.

What it cannot check: a sensor's broken wire. The experiment's world
reaches a part's inputs, not a conductor, so a pulled wire and the loop's
trip on a reading out of its band are not exercised here.
"""

# The pose this run moves to, and the hand calculation of `arm/arm.star`
# there: J1 at 20.67°, so ZT-3 35.67°; C-1 holds 8214 N, give or take its
# seals' friction (200 N Coulomb, assumed), 300 N either way here.
BOOM = mm(300)
STICK = mm(100)

def hold_pose():
    """Before anything runs: the pose the sheet draws, carried by the oil."""
    wait(s(0.5))
    expect(within("ZT-1", mm(202.6), mm(204.6)), "ZT-1 reads C-1's stroke at the drawn pose, 203.6 mm")
    expect(within("ZT-2", mm(139.5), mm(141.5)), "ZT-2 reads C-2's stroke at the drawn pose, 140.5 mm")
    expect(within("ZT-3", deg(24.8), deg(25.2)), "ZT-3 reads J1's 10°, taught at -15°")
    expect(within("PT-11", bar(20.8), bar(22.5)), "PT-11 carries the boom's load, 22.0 bar by hand")
    expect(within("PT-21", bar(9.0), bar(11.0)), "PT-21 carries the stick's pull, 10.5 bar by hand")
    expect(equal("S1", True), "the emergency stop is released")
    expect(equal("U1.ready", True), "the drive reports ready")

def pressure_up():
    mark("pump on, pressure loop on")
    set("U1.run", True)
    set("H1", True)
    set(loop("pressure").enable, True)
    until(above("PT-1", bar(95)), timeout = s(5))
    wait(s(3))
    expect(within("PT-1", bar(90), bar(115)), "the pressure loop holds PT-1 near 100 bar")

def move():
    mark("move to the pose")
    set(loop("boom").enable, True)
    set(loop("stick").enable, True)
    set(loop("boom").setpoint, BOOM)
    set(loop("stick").setpoint, STICK)
    until(within("ZT-1", mm(297.5), mm(302.5)) & within("ZT-2", mm(97.5), mm(102.5)), timeout = s(15))
    hold(within("ZT-1", mm(297.5), mm(302.5)) & within("ZT-2", mm(97.5), mm(102.5)),
        s(3), "the boom and the stick settle within 2.5 mm")
    expect(within("ZT-3", deg(35.27), deg(36.07)),
        "ZT-3 agrees with the geometry for C-1 at 300 mm: 35.7°")
    expect(within(truth("C-1").F, N(7914), N(8514)),
        "C-1 carries the boom's load at this pose, 8210 N by hand")

def emergency_stop():
    mark("emergency stop")
    set(world("S1").closed, False)
    wait(s(0.2))
    expect(equal("S1", False), "the cabinet reads the emergency stop")
    # What the controller does on reading it: its loops to manual, which
    # writes each loop's safe output, the valves centred and the reference
    # at 0, and the drive's run off.
    set(loop("boom").enable, False)
    set(loop("stick").enable, False)
    set(loop("pressure").enable, False)
    set("U1.run", False)
    wait(s(0.5))
    expect(below(truth("U1").f, Hz(1)), "the drive has stopped the pump")
    expect(within(truth("YV-1").x, -0.01, 0.01) & within(truth("YV-2").x, -0.01, 0.01), "both spools centre")
    hold(within("ZT-1", mm(297), mm(303)) & within("ZT-2", mm(97), mm(103)), s(2), "the arm stays where it is")
    mark("released")
    set(world("S1").closed, True)
    wait(s(0.5))
    expect(equal("S1", True), "the cabinet reads it released")

def relief():
    mark("relief: C-1 into its end stop, the pressure loop off")
    set("U1.run", True)
    set("U1.reference", 1)
    set("YV-1", 0.5)
    until(above("ZT-1", mm(398)), timeout = s(15))
    until(above("PT-1", bar(135)), timeout = s(10))
    hold(within("PT-1", bar(135), bar(150)), s(2), "RV-1 holds the pressure at its 140 bar, under SAF-1's 150")
    expect(above("PT-11", bar(130)), "C-1's cap side is at the relief's pressure, on its stop")
    set("YV-1", 0)
    set("U1.reference", 0)

def sequence():
    hold_pose()
    pressure_up()
    move()
    emergency_stop()
    relief()

def make_safe():
    set(loop("boom").enable, False)
    set(loop("stick").enable, False)
    set(loop("pressure").enable, False)
    set("YV-1", 0)
    set("YV-2", 0)
    set("U1.reference", 0)
    set("U1.run", False)
    set("H1", False)

experiment(
    plant = "../plant.star",
    control = "../control.star",
    electrical = OFF,
    record = SIGNALS,
    sequence = sequence,
    always = make_safe,
)
