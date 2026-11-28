"""The motor cable's W left off: the drive runs, the motor does not."""

def run():
    set("U1.run", True)
    set("U1.reference", 1)
    wait(s(3))
    expect(above(truth("U1").f, Hz(45)), "the drive puts out its frequency")
    expect(below(truth("M-1").n, rpm(1)), "the motor, fed on two phases, does not turn")
    expect(below("PT-1", bar(1)), "and nothing builds pressure")

experiment(plant = "../plant.star", config = {"open_phase": True}, sequence = run)
