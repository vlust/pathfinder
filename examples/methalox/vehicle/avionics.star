"""Avionics box AV-1: three D38999 wall mounting receptacles, and the flight
computer behind them.

J1 takes the LOX tank's circuits, J2 the LCH4 tank's and J3 the bus, the
contactor coil and the RS-485 link to the station. Each is keyed apart,
so no harness plug fits the wrong one. The flight computer is the board
inside, drawn here as the edge of this design: step 7 of the plan builds
boards.
"""
load("@hardware/d38999.star", "D38999", "WALL_MOUNT", "PINS", "KEY_N", "KEY_A", "KEY_B", "A_13_98")
load("//lib/interfaces.star", "PowerAtBox", "TankAtBox")
load("//lib/parts.star", "FlightComputer")

lox = io(TankAtBox)
ch4 = io(TankAtBox)
power = io(PowerAtBox)

Presentation(kind = "avionics box")

fc = FlightComputer("A1", purpose = "flight computer")

# --- The wall ------------------------------------------------------------------------
# Face A to G carry the circuits the harness brings; the back of each cavity
# is the board's pin for it.
j1 = D38999("J1", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_N,
    faceA = lox.p_p, faceB = lox.p_n, faceC = lox.t_p, faceD = lox.t_n, faceE = lox.fill_out,
    faceF = lox.vent_out, faceG = lox.valve_ret,
    backA = fc.lox_p_p, backB = fc.lox_p_n, backC = fc.lox_t_p, backD = fc.lox_t_n, backE = fc.lox_fill,
    backF = fc.lox_vent, backG = fc.lox_ret,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "LOX tank")
j2 = D38999("J2", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_A,
    faceA = ch4.p_p, faceB = ch4.p_n, faceC = ch4.t_p, faceD = ch4.t_n, faceE = ch4.fill_out,
    faceF = ch4.vent_out, faceG = ch4.valve_ret,
    backA = fc.ch4_p_p, backB = fc.ch4_p_n, backC = fc.ch4_t_p, backD = fc.ch4_t_n, backE = fc.ch4_fill,
    backF = fc.ch4_vent, backG = fc.ch4_ret,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "LCH4 tank")
j3 = D38999("J3", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_B,
    faceA = power.bus_p, faceB = power.bus_n, faceC = power.coil_out, faceD = power.coil_ret,
    faceE = power.data_a, faceF = power.data_b, faceG = power.data_screen,
    backA = fc.bus_p, backB = fc.bus_n, backC = fc.coil_out, backD = fc.coil_ret, backE = fc.data_a,
    backF = fc.data_b, backG = fc.data_screen,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "power and data")
