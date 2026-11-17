"""The potentials and connections this project's sheets share."""
load("@hardware/interfaces.star", "DigitalOut24V", "Loop420", "Rtd2Wire")

# A supply's nets carry a class: this project's word for what a potential is.
Dc24 = net("electrical", netclass = "dc24v")
Dc0 = net("electrical", netclass = "dc0v")
Pe = net("electrical", netclass = "pe")
Dc24V = interface(p = Dc24, n = Dc0, pe = Pe)
DigitalIn24V = interface(feed = Net, sig = Net)

# The four contacts of one wall connector.
Four = interface(c1 = Net, c2 = Net, c3 = Net, c4 = Net)

# Every circuit the field harness carries to the junction box.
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
