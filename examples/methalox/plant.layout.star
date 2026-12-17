"""How METHALOX is built: the umbilical's two hoses, from the skid's tees
to the vehicle's fill couplings."""
load("@pf/harness.star", "Labels", "Section")
load("@hardware/milspec.star", "M22759_16_16_2", "M22759_16_16_6", "M22759_16_20_4", "M22759_16_20_5",
    "M22759_16_20_7", "M22759_16_20_8")
load("@hardware/markers.star", "TMS_SCE_1_8")

load("@hardware/process.star", "Tube")
load("@pf/power.star", "PowerStudy")

# Evaluate simultaneous operation at a 40 °C design ambient.
PowerStudy(ambient = degC(40))

Tube("H-1", station.fill.lox, vehicle.fill.lox, length = mm(8000), pn = bar(40), dn = DN(10))
Tube("H-2", station.fill.ch4, vehicle.fill.ch4, length = mm(8000), pn = bar(40), dn = DN(10))

def umbilical():
    # Coloured by what each carries, as the vehicle harness is: the charge
    # positive red, its return blue, RS-485 A violet and B grey, the present
    # loop's feed yellow and its signal green.
    M22759_16_16_2("W1", x1.back1, p1.backC)
    M22759_16_16_6("W2", x1.back2, p1.backG)
    M22759_16_20_7("W3", x1.back3, p1.backA)
    M22759_16_20_8("W4", x1.back4, p1.backB)
    M22759_16_20_4("W5", x1.back5, p1.backE)
    M22759_16_20_5("W6", x1.back6, p1.backF)

    # --- Labels: on every conductor end at a connector or a splice, and on
    # every cable end; their texts come from the designators.
    Labels(conductor = TMS_SCE_1_8)

    # --- Where it runs: one section, station to vehicle -----------------------
    Section(x1, p1, mm(8000))
    Harness(name = "W-UMB-1")

Location("W-UMB-1", umbilical, x1, p1)
System(name = "METHALOX")
