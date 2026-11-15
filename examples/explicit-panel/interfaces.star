"""The potentials and connections this example's sheets share."""
Dc24 = net("electrical", netclass = "dc24v")
Dc0 = net("electrical", netclass = "dc0v")
Pe = net("electrical", netclass = "pe")
AcL = net("electrical", netclass = "ac-l")
AcN = net("electrical", netclass = "ac-n")
Ac230 = interface(L = AcL, N = AcN, PE = Pe)
DigitalIn24V = interface(feed = Net, sig = Net)
