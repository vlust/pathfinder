"""A fixture board: a serial flash on a header, decoupled and protected,
with two indicators on its select and clock lines."""
load("@pf/board.star", "Capacitor", "CrystalGnd", "MountingHole", "PinHeader", "TestPoint", "Tvs")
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
c1 = Capacitor("C1", value = "100nF", package = "0402", p1 = vcc, p2 = gnd)
d1 = Tvs("D1", reverse_standoff_voltage = "3.3V", a = gnd, k = vcc)
y1 = CrystalGnd("Y1", frequency = "16MHz", package = "3225_4Pin", xin = osc_in, xout = osc_out, gnd = gnd)

# What it is reached by.
j1 = PinHeader("J1", pins = 6, mount = "THT", p1 = vcc, p2 = gnd, p3 = spi.cs, p4 = spi.clk, p5 = spi.mosi,
    p6 = spi.miso)
tp1 = TestPoint("TP1", variant = "Pad_D1.0mm", p1 = vcc)

# The indicators.
Channel("LED1", drive = spi.cs, gnd = gnd, color = "green")
Channel("LED2", drive = spi.clk, gnd = gnd, color = "red")

# Its mounting.
h1 = MountingHole("H1", diameter = "M3", p1 = gnd)

Board(layers = 4)
