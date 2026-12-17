"""Tank pressure from the transmitter's receptacle to the avionics wall."""
load("@hardware/druck.star", "UNIK5000F_PTX_L")
load("@hardware/interfaces.star", "Loop420")
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_N", "A_9_35", "M85049_69_09N")
load("@hardware/milspec.star", "M27500_22SB2T23")

tag = config(str)
plug_number = config(int)
wire_number = config(int)
cut = config(mm, default = mm(0))
purpose = config(str)
tap = io(Line)
pair = io(Loop420)
at_box = io(Loop420)
Presentation(kind = "Pressure measurement", draw = FRAME)
loop = Loop420("PT-" + tag)
shell = Net("PT-%s.shell" % tag)
sensor = UNIK5000F_PTX_L("PT-" + tag, process = tap, loop = loop, shell = shell, tag = "PT-" + tag,
    purpose = "%s tank pressure" % purpose)

# The screen is bonded at the device backshell and cut back at the box.
plug = D38999("P%d" % plug_number, style = PLUG, arrangement = A_9_35, contacts = SOCKETS, key = KEY_N,
    backshell = M85049_69_09N, face1 = loop.p, face2 = loop.n, shell = shell,
    back1 = pair.p, back2 = pair.n, back3 = NotConnected(), back4 = NotConnected(), back5 = NotConnected(),
    back6 = NotConnected(), screen = Net("W%d.S" % wire_number), purpose = "PT-%s %s tank pressure" % (tag, purpose))
cable = M27500_22SB2T23("W%d" % wire_number, length = cut if cut.value else None,
    a1 = plug.back1, a2 = plug.back2, aS = plug.screen, b1 = pair.p, b2 = pair.n)
NotConnected(cable.bS)
