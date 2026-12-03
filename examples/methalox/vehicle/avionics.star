"""Avionics box AV-1: three D38999 wall mounting receptacles, and the flight
computer behind them.

J1 takes the LOX tank's circuits, J2 the LCH4 tank's and J3 the bus, the
contactor coil and the RS-485 link to the station. Each is keyed apart,
so no harness plug fits the wrong one. The flight computer, A1, is the
board inside: a pigtail joins the back of each receptacle to its header on
the board, cavity A to G as pin 1 to 7, so each circuit has a net here,
between the wall and the board, of its own.
"""
load("@hardware/d38999.star", "D38999", "WALL_MOUNT", "PINS", "KEY_N", "KEY_A", "KEY_B", "A_13_98")
load("//lib/interfaces.star", "PowerAtBox", "TankAtBox")

FlightComputer = Module("flight-computer.star")

lox = io(TankAtBox)
ch4 = io(TankAtBox)
power = io(PowerAtBox)

Presentation(kind = "avionics box")

# --- Nets ----------------------------------------------------------------------------
# Each circuit between the back of its receptacle and the board.
lox_board = TankAtBox("LOX.board")
ch4_board = TankAtBox("LCH4.board")
power_board = PowerAtBox("power.board")

# --- The board ---------------------------------------------------------------------
fc = FlightComputer(name = "A1", lox = lox_board, ch4 = ch4_board, power = power_board)

# --- The wall ------------------------------------------------------------------------
# Face A to G carry the circuits the harness brings; the back of each cavity
# is the circuit's net on the board's side.
j1 = D38999("J1", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_N,
    faceA = lox.p_p, faceB = lox.p_n, faceC = lox.t_p, faceD = lox.t_n, faceE = lox.fill_out,
    faceF = lox.vent_out, faceG = lox.valve_ret,
    backA = lox_board.p_p, backB = lox_board.p_n, backC = lox_board.t_p, backD = lox_board.t_n,
    backE = lox_board.fill_out, backF = lox_board.vent_out, backG = lox_board.valve_ret,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "LOX tank")
j2 = D38999("J2", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_A,
    faceA = ch4.p_p, faceB = ch4.p_n, faceC = ch4.t_p, faceD = ch4.t_n, faceE = ch4.fill_out,
    faceF = ch4.vent_out, faceG = ch4.valve_ret,
    backA = ch4_board.p_p, backB = ch4_board.p_n, backC = ch4_board.t_p, backD = ch4_board.t_n,
    backE = ch4_board.fill_out, backF = ch4_board.vent_out, backG = ch4_board.valve_ret,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "LCH4 tank")
j3 = D38999("J3", style = WALL_MOUNT, arrangement = A_13_98, contacts = PINS, key = KEY_B,
    faceA = power.bus_p, faceB = power.bus_n, faceC = power.coil_out, faceD = power.coil_ret,
    faceE = power.data_a, faceF = power.data_b, faceG = power.data_screen,
    backA = power_board.bus_p, backB = power_board.bus_n, backC = power_board.coil_out,
    backD = power_board.coil_ret, backE = power_board.data_a, backF = power_board.data_b,
    backG = power_board.data_screen,
    backH = NotConnected(), backJ = NotConnected(), backK = NotConnected(), purpose = "power and data")
