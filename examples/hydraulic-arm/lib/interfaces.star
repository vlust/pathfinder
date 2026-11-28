"""The nets and interfaces the hydraulic arm's sheets share.

A circuit has a net at each end of the cable that carries it: the cabinet's
wall receptacle has the trunk's circuits on its face, the machine's
bulkhead has them on its own, and the trunk's conductors make the two one
node. So each end has its own instance of an interface.
"""

"""The cabinet's 24 V DC control supply, behind its breaker."""
Dc24 = net(Net, netclass = "dc24v")
"""The 24 V the emergency stop switches: the valves' supply and the
EtherCAT outputs' power segment. Orange, as a switched control voltage."""
Dc24Stop = net(Net, netclass = "dc24v-stop")
"""The 24 V supply's 0 V."""
Dc0 = net(Net, netclass = "dc0v")
"""Protective earth."""
Pe = net(Net, netclass = "pe")
"""A mains phase."""
AcL = net(Net, netclass = "ac-l")

"""Three-phase mains, 400 V, no neutral: a drive and a three-phase supply
need none."""
Ac400 = interface(L1 = AcL, L2 = AcL, L3 = AcL, PE = Pe)

"""The motor cable where it lands: three phases and protective earth. Its
screen is clamped in an EMC gland at each end, which is no connection."""
MotorLeads = interface(u = Net, v = Net, w = Net, pe = Pe)

"""The two proportional valves' circuits on the size 20 connector J10/J1:
per valve its 24 V supply and 0 V, the ±10 V command pair and its screen,
and the housing's protective earth."""
Valves = interface(
    yv1_supply = Net, yv1_zero = Net, yv1_cmd_p = Net, yv1_cmd_n = Net, yv1_screen = Net, yv1_pe = Net,
    yv2_supply = Net, yv2_zero = Net, yv2_cmd_p = Net, yv2_cmd_n = Net, yv2_screen = Net, yv2_pe = Net)

"""The sensors' circuits on the 22D connector J11/J2. Each cylinder's
measuring system is two screened pairs: supply and 0 V, signal and its
ground. ZT-3 is a three-wire sensor on one screened triple; each pressure
transmitter is a screened pair, as is the filter's clogging switch."""
Sensors = interface(
    zt1_supply = Net, zt1_zero = Net, zt1_signal = Net, zt1_ground = Net, zt1_screen_a = Net, zt1_screen_b = Net,
    zt2_supply = Net, zt2_zero = Net, zt2_signal = Net, zt2_ground = Net, zt2_screen_a = Net, zt2_screen_b = Net,
    zt3_supply = Net, zt3_zero = Net, zt3_signal = Net, zt3_screen = Net,
    pt1_p = Net, pt1_n = Net, pt1_screen = Net,
    pt11_p = Net, pt11_n = Net, pt11_screen = Net,
    pt21_p = Net, pt21_n = Net, pt21_screen = Net,
    f1_feed = Net, f1_sig = Net, f1_screen = Net)

"""What crosses from the machine harness to the boom's own harness at the
D38999 on the boom: the stick cylinder's measuring system and PT-21."""
Boom = interface(
    zt2_supply = Net, zt2_zero = Net, zt2_signal = Net, zt2_ground = Net, zt2_screen_a = Net, zt2_screen_b = Net,
    pt21_p = Net, pt21_n = Net, pt21_screen = Net)

"""The four hoses from the valve manifold to the two cylinders."""
ArmLines = interface(c1_a = Line, c1_b = Line, c2_a = Line, c2_b = Line)

"""A proportional valve's circuits at its own connector: its supply and 0 V,
its command pair and its housing's earth."""
ValveAtDevice = interface(supply = Net, zero = Net, cmd_p = Net, cmd_n = Net, pe = Net)

"""A cylinder's position measuring system at its M16: its supply and 0 V, the
4-20 mA signal and the signal ground it returns on."""
MeasuringAtDevice = interface(supply = Net, zero = Net, signal = Net, ground = Net)
