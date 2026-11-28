"""The loops of ARM-1, run by the cabinet's controller every 20 ms: the
supply pressure by the pump's speed, and each cylinder's position by its
valve.

Every gain was found on the simulation (`sim/move.star`, OFF depth), and
what was tried is said beside it. A drive with no unit, the valves' spool
command (-1 to 1) and the drive's speed reference (0 to 1), is written as a
percent of its span.
"""

# The supply pressure. Without the accumulator no gain worked: the P
# gallery's 50 cm³ of oil rises hundreds of bar a second per tenth of the
# pump's speed, and a PI at 0.5 %/bar, ti 0.5 s cycled between 80 and 140
# bar at idle, the pump starting and stopping twice a second. With AC-1
# (0.75 l at 70 bar precharge, about 4 cm³/bar at 100 bar): 1 %/bar, ti 2 s
# was sluggish, dropping to 78 bar while both cylinders moved and
# overshooting to 126 after; 3 %/bar, ti 1.5 s holds 88 to 110 bar through
# the same moves. At idle the pump stops (its output reaches 0) and the
# accumulator carries the leakage, so the pressure sits a few bar over the
# setpoint, the loop limited: a fixed pump cannot take oil back. The drive's
# ramps are 0.3 s (U1's ramp_up, ramp_down); at the factory's 10 s, or the
# 2 s first tried, the pump could not follow at all.
loop(
    "pressure",
    measure = "PT-1",
    drive = "U1.reference",
    kp = percent(3) / bar(1),
    ti = s(1.5),
    low = percent(0),
    high = percent(100),
    safe = 0,
    setpoint = bar(100),
    doc = "supply pressure, by the pump's speed",
)

# The boom. The cylinder is an integrator, its speed in proportion to the
# spool's opening past its overlap (5 % of travel, assumed: the data sheet
# says "sufficient positive overlap"), so the deadband compensation jumps
# exactly that. PI at 1 %/mm, ti 2 s overshot 11 mm, the integral wound
# up while the setpoint ramped; P alone at 2 %/mm left 1.3 mm standing,
# the error too small to open the spool past its overlap; 2 %/mm, ti 3 s
# settles within 1.5 mm in about 3 s with under 2 mm of overshoot. The
# setpoint ramps at 25 mm/s: at 40 mm/s both cylinders together asked more
# than the pump's 11.6 l/min and pulled the supply down to 40 bar.
loop(
    "boom",
    measure = "ZT-1",
    drive = "YV-1",
    kp = percent(2) / mm(1),
    ti = s(3),
    low = percent(-100),
    high = percent(100),
    rate = mm(25) / s(1),
    deadband = percent(5),
    safe = 0,
    setpoint = mm(200),
    doc = "boom cylinder position",
)

# The stick. C-2 is smaller (19.6 cm² cap, 13.5 cm² annulus against C-1's
# 31.2), so the same spool moves it 1.6 to 2.3 times faster: at 2 %/mm it
# rang while both moved, the boom's PT-11 swinging 30 bar with it; 1.5
# %/mm, ti 3 s does not.
loop(
    "stick",
    measure = "ZT-2",
    drive = "YV-2",
    kp = percent(1.5) / mm(1),
    ti = s(3),
    low = percent(-100),
    high = percent(100),
    rate = mm(25) / s(1),
    deadband = percent(5),
    safe = 0,
    setpoint = mm(140),
    doc = "stick cylinder position",
)
