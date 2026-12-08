"""Two cuts of one material, one measured and one awaiting a cut dimension.

`spec` exists so a review build can re-specify the stock without touching the
instances that are cut from it, which moves them to a different part group.
The harness connects nothing: its cuts and its sleeve are how it is built,
in materials.layout.star.
"""
count = config("count", int)
spec = config("spec", str, default = "0.5 mm2 copper")
