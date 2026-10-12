# 09 · A small board with a header into a harness

**Stresses:** copper that is a net, not a component; a board connector whose
pad and mating contact are the same pin; a module boundary net with several
ports on it; where KiCad (or a Zener project) attaches.

## Hardware

A sensor board: a microcontroller U1, a pull-up R1, a decoupling capacitor
C1, a four-pin header J1 carrying 3V3, GND, SDA, SCL. A harness plugs onto
J1 and runs to the cabinet.

## Authoring

```python
# sensor-board.star
I2cPower = interface(v3 = Net, gnd = Net, sda = Net, scl = Net)
j1 = io("j1", I2cPower)
U1 = Mcu("U1", vdd = j1.v3, vss = j1.gnd, sda = j1.sda, scl = j1.scl, …)
R1 = Resistor("R1", a = j1.sda, b = j1.v3, value = kohm(4.7))
C1 = Capacitor("C1", a = j1.v3, b = j1.gnd, value = nf(100))
J1 = Header4("J1", pins = {"1": j1.v3, "2": j1.gnd, "3": j1.sda, "4": j1.scl})
Board("SENSOR-BOARD")

Header4 = ComponentType("hardware.Header254x4",
    pins = {"1": Net, "2": Net, "3": Net, "4": Net},
    nets = [],                                    # pad and contact are one pin
    mating = {"face": ["1", "2", "3", "4"], "gender": "male", "family": "2.54-header"},
    part = {"kind": "header", "footprint": "PinHeader_1x04_P2.54mm"})
```

Three things to notice. The traces are the module's nets `j1.sda` and so on,
with no component for the copper, by the rule that a trace has no identity of
its own. The header has no net of its own because pin 1 is the pad and the mating
contact at once. And `Board()` is an aspect like `Harness()`.

## Records

```
SENSOR-BOARD             module, assembly = {kind: board}, io j1.* → four nets
SENSOR-BOARD/net:j1.sda  U1:sda, R1:a, J1:3
SENSOR-BOARD/U1, R1, C1, J1   components; nets of their own: none
```

Twenty-odd ports, four nets, none of them owned by a component. It is Zener's data model exactly, and
a Zener project could be imported into this shape with no loss.

## Derived

**Boundary** of SENSOR-BOARD, field `j1.sda`: inside `U1:sda`, `R1:a`,
`J1:3`; outside, the harness plug's `face.3`.

This is the one place the set found that "where is this io reached" has more
than one answer. In a harness or cabinet the io net had exactly one port
inside (a connector face or a terminal side), so v1's declared access and
v2's derived boundary coincide. On a board the net is a trace with three
pads on it. All three are *on the boundary net*; only one is *the plug*.

The resolution is not a declaration. J1 is the one with a mating aspect whose
face includes the port. A viewer drawing the board as a black box picks J1:3
for that reason; a netlist exporter lists all three. **Boundary is a set;
"the connector" is a library judgement from the mating aspect.** v1's
`expose(j1, at = J1)` wrote that judgement by hand.

**Mates.** J1 (male, face 1 to 4) and the harness plug X1 (female, face.1 to
face.4) share four nets: one pair, same derivation as design 06.

**KiCad export** (a board crate, or Zener's own tooling): per board module,
the netlist is its nets and the pads on them, footprints come from the part
aspect, and the layout is a `.kicad_pcb` that the board crate owns and that
references instances by path. Nothing of it enters the IR.

**Simulation** (design 11): R1 and C1 carry model aspects; the trace nets
are SPICE nodes directly. Nothing to merge, because no component has a net of its own.

## Verdict

One interpretation fixed: the derived boundary is a set of ports, and the
connector among them is recognised, not declared. No kernel change. The
board-level data model is Zener's, which is the compatibility the vision
asked for.
