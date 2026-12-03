"""A fixture board: a serial flash on a header, decoupled and protected,
with two indicators on its select and clock lines."""
load("@pf/board.star", "Capacitor", "CrystalGnd", "MountingHole", "PinHeader", "TestPoint", "Tvs", "RoundPad",
    "CHIP_0402", "XTAL_3225_4PIN", "THT", "GREEN", "RED", "M3")
load("parts.star", "Flash")

Channel = Module("channel.star")
Spi = interface(cs = Net, clk = Net, mosi = Net, miso = Net)

vcc = Net()
gnd = Net()
spi = Spi()
osc_in = Net()
osc_out = Net()

# The flash, decoupled and protected.
u1 = Flash("U1", cs = spi.cs, do = spi.miso, wp = vcc, gnd = gnd, di = spi.mosi, clk = spi.clk,
    hold = NotConnected(), vcc = vcc)
c1 = Capacitor("C1", value = nF(100), package = CHIP_0402, p1 = vcc, p2 = gnd)
d1 = Tvs("D1", reverse_standoff_voltage = V(3.3), a = gnd, k = vcc)
y1 = CrystalGnd("Y1", frequency = MHz(16), package = XTAL_3225_4PIN, xin = osc_in, xout = osc_out, gnd = gnd)

# What it is reached by.
j1 = PinHeader("J1", pins = 6, mount = THT, p1 = vcc, p2 = gnd, p3 = spi.cs, p4 = spi.clk, p5 = spi.mosi,
    p6 = spi.miso)
tp1 = TestPoint("TP1", shape = RoundPad(mm(1)), p1 = vcc)

# The indicators.
Channel("LED1", drive = spi.cs, gnd = gnd, color = GREEN)
Channel("LED2", drive = spi.clk, gnd = gnd, color = RED)

# Its mounting.
h1 = MountingHole("H1", thread = M3, p1 = gnd)

Board(layers = 4)
