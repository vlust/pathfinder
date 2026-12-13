"""SCHURTER SPT time-lag cartridge fuses. Ratings from the variants table."""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "FUSE")
load("@pf/ratings.star", "AC", "DC")

def _spt(mpn, current, dc_voltage):
    return ComponentType("schurter.SPT_" + mpn.replace(".", "_"), parent = FUSE,
        part = Part(manufacturer = "SCHURTER", mpn = mpn, series = "SPT", size = "5 x 20 mm",
            characteristic = "T", rated_current = current,
            rated_voltage = [AC(voltage = V(250)), DC(voltage = dc_voltage, standard = "UL")]),
        datasheet = "https://www.schurter.com/en/datasheet/SPT_5x20",
        doc = "SPT 5 x 20 mm time-lag cartridge fuse.")

SPT_5X20_T1A = _spt("0001.2504", A(1), V(300))
SPT_5X20_T4A = _spt("0001.2510", A(4), V(150))
