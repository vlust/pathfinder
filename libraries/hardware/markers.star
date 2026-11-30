"""Wire and cable markers, as the pages linked from each part state them.

A harness says once which marker goes where, `Labels(conductor = ...,
cable = ...)`; every label's text is derived from designators.
"""

_TMS = "https://www.dalroad.com/wp-content/uploads/2019/01/TMS-SCE.pdf"

"""TE TMS-SCE-1/8-2.0-9: a white heat-shrink marker sleeve, 3:1, for 1.1 to
2.6 mm, SAE-AMS-DTL-23053/5 (TE's TMS-SCE datasheet, ordering code 9 white)."""
TMS_SCE_1_8 = Part(kind = "marker-sleeve", manufacturer = "TE Connectivity", mpn = "TMS-SCE-1/8-2.0-9",
    colour = "white", fits = (mm(1.1), mm(2.6)), shrink = "3:1", datasheet = _TMS)

"""TE TMS-SCE-1/4-2.0-9: a white heat-shrink marker sleeve, 3:1, for 2.3 to
5.4 mm."""
TMS_SCE_1_4 = Part(kind = "marker-sleeve", manufacturer = "TE Connectivity", mpn = "TMS-SCE-1/4-2.0-9",
    colour = "white", fits = (mm(2.3), mm(5.4)), shrink = "3:1", datasheet = _TMS)
