"""The stand's named circuits: the field the harness carries between the
cabinet and the junction box. Which contact, terminal and conductor carries
each is written out where each is passed."""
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
