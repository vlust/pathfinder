"""The housing of control cabinet CAB-1: its enclosure, and the earth stud
fixed in it.

The stud comes with the enclosure and is fitted with it. W1's screen drain
lands on it; W3's lands on a PE block on the rail instead, to show both
ways. Neither the enclosure nor the stud stands on a rail of the panel.

The cabinet's sheet draws the housing open, in a frame, so the stud and the
screen that lands on it are read there with everything else.
"""
load("@hardware/mechanical.star", "CabinetEnclosure")
load("@hardware/electrical.star", "EarthStud")

screen = io("screen", Net)

Presentation(kind = "cabinet housing", draw = "frame")

CabinetEnclosure("ENCLOSURE")
# W1's drain lands straight on the earth stud, in a ring lug: a 24 AWG drain
# is too thin for a ground block, which takes 22 AWG and up.
EarthStud("PE1", PE = screen, purpose = "W1 screen earth")
