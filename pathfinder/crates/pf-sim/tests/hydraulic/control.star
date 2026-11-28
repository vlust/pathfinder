"""The fixture arm's loops: each cylinder's position on its proportional
valve, and the pump's pressure on the drive's speed reference, so the
fixed pump does not dump over the relief at idle. Gains are a first
tuning on the fixture, not a design: an operator screen's test needs loops
that move the arm and hold it."""

loop(
    "boom",
    measure = "ZT-1",
    drive = "YV-1",
    kp = percent(2.5) / mm(1),
    ti = s(2),
    low = -1,
    high = 1,
    rate = mm(150) / s(1),
    safe = 0,
    setpoint = mm(318),
    doc = "the boom cylinder's stroke",
)

loop(
    "stick",
    measure = "ZT-2",
    drive = "YV-2",
    kp = percent(2.5) / mm(1),
    ti = s(2),
    low = -1,
    high = 1,
    rate = mm(150) / s(1),
    safe = 0,
    setpoint = mm(300),
    doc = "the stick cylinder's stroke",
)

loop(
    "pressure",
    measure = "PT-1",
    drive = "U1.reference",
    kp = percent(2.5) / bar(1),
    ti = s(1),
    low = 0,
    high = 1,
    safe = 0,
    setpoint = bar(120),
    doc = "the pump's pressure, on the drive's speed",
)
