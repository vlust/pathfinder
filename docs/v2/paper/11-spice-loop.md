# 11 · SPICE export of the 4-20 mA loop

**Stresses:** the one thing a component's nets were feared to be too deep for: a wire
that is ideal for tracing and a resistor for simulation. The export is a
consumer, the kernel is untouched, and this design shows the exact rules.

## Hardware

Design 02's pressure loop: EL3054 supply point 2 feeds +24 V through
hook-up wire W-P1 to terminal X1.3, out on field cable W102 core 1 to
PT-101, back on core 2 to X1.4, through W-P2 into EL3054 input 1, which
measures the loop current across its internal shunt to the 0 V contact.

## Authoring

Nothing on the sheet changes. The library types gain a `model` aspect:

```python
hookup_wire = lambda colour, gauge: ComponentType(…, nets = [["a", "b"]],
    model = {"spice": {"element": "R", "between": ["a", "b"],
                       "value": "{rho_cu} * {length} / {area}", "params": {"area": gauge}}})

PressureTransmitter = ComponentType("hardware.PressureTransmitter", pins = {"process": Line, "p": Pin("1", Net), "n": Pin("2", Net)},
    model = {"spice": {"element": "B", "between": ["1", "2"],
                       "value": "I = 4m + 16m * V(pressure)/40", "requires": {"compliance_v": 12}}})

EL3054 = ComponentType("beckhoff.EL3054", …, nets = [["+24 V", "2", "4", "6", "8"]],
    model = {"spice": {"subckt": "EL3054", "ports": ["1", "5", "3", "7", "0 V"],
                       "body": "R_in1 1 0V 250 ..."}})         # the shunt per channel; the supply points stay one node

EK1100 = ComponentType("beckhoff.EK1100", …,
    model = {"spice": {"element": "V", "between": ["Up +24 V", "Up 0 V"], "value": 24}})
```

A model names the instance's own ports. That is the only coupling between
the model aspect and the kernel: port names. A module may carry a model too,
attached to the ports on its io nets; the cabinet could be one coarse model
instead of its parts.

## The experiment and the exporter's rules

An experiment names the design, the domain, and how deep to go: per
instance, use its model or descend into its children. The default is to
descend until an instance has a model. The exporter then walks the tree:

1. **Every module-owned net the walk reaches is a SPICE node.**
2. **An instance the experiment stops at is emitted as its model**, across
   the ports it names. Everything inside it is ignored, nets and children
   alike: the model replaces the inside.
3. **A component the walk reaches with no model is ideal:** each of its own
   nets merges its ports' SPICE nodes into one. Terminals, connector
   contacts, ferrules, the EL3054's supply points.
4. **A component with no model and no nets of its own is omitted.** An open
   valve coil with no model, a limit switch. Its ports' nodes stay with
   nothing attached.

## Output

```
* plant, electrical, from pathfinder
V_K1      n_pc24v n_pc0v 24
X_K3      n_card_loop_p … n_pc0v EL3054           ; rule 2: the shunt
R_W_P1    n_pc24v n_x1_3a 0.0103                  ; 300 mm of 0.5 mm2 copper: rule 2
* X1.3 : n_x1_3a = n_x1_3b                        ; rule 3, a terminal is a short
R_W102_1  n_x1_3b n_pt_p 0.124                    ; 3600 mm core 1
B_PT101   n_pt_p n_pt_n I=4m+16m*V(pressure)/40   ; rule 2
R_W102_2  n_pt_n n_x1_4b 0.124
* X1.4 : n_x1_4b = n_x1_4a
R_W_P2    n_x1_4a n_card_in1 0.0103
.end
```

Nets that rule 3 merged are written as aliases rather than renamed, so a
simulation result can be read back onto the pathfinder net it belongs to.

## What it answers

- Loop compliance: at 20 mA the 250 Ω shunt takes 5 V and the 0.27 Ω of
  wire takes 5 mV, leaving PT-101 about 19 V, above its 12 V minimum.
  `require("voltage-drop", at = W102, max_percent = 3)` from design 02 is now
  implemented by the simulation crate and reports **pass** (0.02 %).
- Change W102 to 50 m of 0.25 mm²: 6.9 Ω of wire, 0.14 V of drop, still
  pass. Change the transmitter to one needing 20 V of compliance: 24 − 5 −
  0.14 = 18.9 V, **fail**. The design changed, the sim changed, nothing was
  re-wired by hand.

## What the tracing view still says

Node derivation in the same graph, unchanged: X1.3's two sides, W-P1, W102
core 1 and PT-101's pin 1 are one potential. The simulation never touched
the connectivity truth; it read the same records and applied its own rules
under an experiment that chose how deep to go. Run the same experiment with
"stop at CAB-IO" and the whole cabinet becomes one model between its io
ports; the schematic viewer never notices either way.

## Verdict

Nothing in the kernel. The model aspect's shape and the experiment file are
the open item (O6): `{"spice": {element | subckt, between | ports, value |
body, params}}` served this design, and the only thing the kernel
contributes is that port names inside an instance are stable identifiers.
