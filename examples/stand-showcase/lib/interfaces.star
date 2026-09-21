"""Named circuits and independently stated connector/strip assignments."""
load("@hardware/interfaces.star", "Rtd2Wire", "Loop420", "DigitalOut24V")
Dc24V = interface(p = Net, n = Net, pe = Net)
DigitalIn24V = interface(feed = Net, sig = Net)
Four = interface(c1 = Net, c2 = Net, c3 = Net, c4 = Net)
CONTACTS = {"c1": "1", "c2": "2", "c3": "3", "c4": "4"}
Field = interface(
    rtd1_p = Net,
    rtd1_n = Net,
    loop_p = Net,
    loop_n = Net,
    fill_out = Net,
    fill_ret = Net,
    vent_out = Net,
    vent_ret = Net,
    rtd2_p = Net,
    rtd2_n = Net,
    switch_feed = Net,
    switch_sig = Net,
)
