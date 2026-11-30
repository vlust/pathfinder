"""The nets and interfaces this example's sheets share. The field circuits are
the hardware library's, which its field devices take whole."""
Dc24 = net(Net, netclass = "dc24v")
Dc0 = net(Net, netclass = "dc0v")
Pe = net(Net, netclass = "pe")
AcL = net(Net, netclass = "ac-l")
AcN = net(Net, netclass = "ac-n")
Ac230 = interface(L = AcL, N = AcN, PE = Pe)
