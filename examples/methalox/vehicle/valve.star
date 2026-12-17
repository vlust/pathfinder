"""One tank valve, its device plug and the two legs of the return splice."""
load("@hardware/moog.star", "MOOG_54X135")
load("@hardware/d38999.star", "D38999", "PLUG", "SOCKETS", "KEY_B", "A_9_98")
load("@hardware/interfaces.star", "DigitalOut24V")

tag = config(str)
purpose = config(str)
plug_number = config(int)
a = io(Line)
b = io(Line)
drive = io(DigitalOut24V)
common = io(Net)
at_box = io(DigitalOut24V)
coil = DigitalOut24V(tag)

valve = MOOG_54X135(tag, a = a, b = b, coil = coil, tag = tag, purpose = purpose)
plug = D38999("P%d" % plug_number, style = PLUG, arrangement = A_9_98, contacts = SOCKETS, key = KEY_B,
    faceA = coil.out, faceB = coil.ret, backA = drive.out, backB = drive.ret, backC = NotConnected(),
    purpose = "%s %s" % (tag, purpose))
