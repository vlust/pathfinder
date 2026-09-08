"""The stand's named circuits and physical assignments.

These are design assignments for generic hardware, not vendor pinouts.
The mating connector halves share CABINET_CONTACTS. Terminal positions and
cable core designations are separate decisions even where their numbers match.
"""
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")

Field = interface(
    loop_p = Net,
    loop_n = Net,
    fill_out = Net,
    fill_ret = Net,
    vent_out = Net,
    vent_ret = Net,
    rtd1_p = Net,
    rtd1_n = Net,
)

CABINET_CONTACTS = {
    "loop_p": "1",
    "loop_n": "2",
    "fill_out": "3",
    "fill_ret": "4",
    "vent_out": "5",
    "vent_ret": "6",
    "rtd1_p": "7",
    "rtd1_n": "8",
}

CABINET_TERMINALS = {
    "loop_p": "1",
    "loop_n": "2",
    "fill_out": "3",
    "fill_ret": "4",
    "vent_out": "5",
    "vent_ret": "6",
    "rtd1_p": "7",
    "rtd1_n": "8",
}

JUNCTION_TERMINALS = {
    "loop_p": "1",
    "loop_n": "2",
    "fill_out": "3",
    "fill_ret": "4",
    "vent_out": "5",
    "vent_ret": "6",
    "rtd1_p": "7",
    "rtd1_n": "8",
}

HARNESS_CORES = {
    "loop_p": "1",
    "loop_n": "2",
    "fill_out": "3",
    "fill_ret": "4",
    "vent_out": "5",
    "vent_ret": "6",
    "rtd1_p": "7",
    "rtd1_n": "8",
}
