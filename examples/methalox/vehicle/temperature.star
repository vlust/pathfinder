"""Tank temperature from the RTD's receptacle to the avionics wall."""
load("@hardware/cpi.star", "TS1000_PT100")
load("@hardware/interfaces.star", "Rtd2Wire")
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_A", "A_9_35", "M85049_69_09N")
load("@hardware/milspec.star", "M27500_22SB2T23")

tag = config(str)
plug_number = config(int)
wire_number = config(int)
purpose = config(str)
well = io(Line)
pair = io(Rtd2Wire)
at_box = io(Rtd2Wire)
Presentation(kind = "Temperature measurement", draw = FRAME)
rtd = Rtd2Wire("TT-" + tag)
shell = Net("TT-%s.shell" % tag)
sensor = TS1000_PT100("TT-" + tag, well = well, rtd = rtd, shell = shell, tag = "TT-" + tag,
    purpose = "%s tank temperature" % purpose)

# The screen is bonded at the device backshell and cut back at the box.
plug = D38999("P%d" % plug_number, style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_A,
    backshell = M85049_69_09N, face1 = rtd.p, face2 = rtd.n, shell = shell,
    back1 = pair.p, back2 = pair.n, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = Net("W%d.S" % wire_number), purpose = "TT-%s %s tank temperature" % (tag, purpose))
cable = M27500_22SB2T23("W%d" % wire_number,
    a1 = plug.back1, a2 = plug.back2, aS = plug.screen, b1 = pair.p, b2 = pair.n)
NotConnected(cable.bS)
