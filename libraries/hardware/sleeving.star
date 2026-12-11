"""Harness sleeving, as the pages linked from each part state it.

A cover is a part a harness section is sleeved in, cut to the section's
length: `Section(b1, b2, mm(1200), cover = PTN0_50)`.
"""
load("@pf/components.star", "ComponentType")
load("@pf/generics.star", "SLEEVE")

"""Techflex Flexo PET PTN0.50: braided PET sleeving, 1/2 in nominal,
expanding from 1/4 to 3/4 in, -70 to 125 °C (Allied Wire & Cable's page)."""
PTN0_50 = ComponentType("techflex.PTN0.50", parent = SLEEVE, part = Part(manufacturer = "Techflex", mpn = "PTN0.50", designation = "Flexo PET 1/2 in",
    material = "PET", expansion = (mm(6.35), mm(19.05)), temperature = "-70 to 125 °C",
    datasheet = "https://www.awcwire.com/product/ptn0-50"), datasheet = "https://www.awcwire.com/product/ptn0-50")

"""Techflex Flexo PET PTN0.25: braided PET sleeving, 1/4 in nominal,
expanding from 1/8 to 7/16 in, -70 to 125 °C (Allied Wire & Cable's page)."""
PTN0_25 = ComponentType("techflex.PTN0.25", parent = SLEEVE, part = Part(manufacturer = "Techflex", mpn = "PTN0.25", designation = "Flexo PET 1/4 in",
    material = "PET", expansion = (mm(3.18), mm(11.11)), temperature = "-70 to 125 °C",
    datasheet = "https://www.awcwire.com/product/ptn0-25"), datasheet = "https://www.awcwire.com/product/ptn0-25")
