"""Scoped validation: a mismatched connector pair crossing two cabinets.

The connector family is a demonstration specification, not selected hardware.
Set wrong_key=False to resolve the mismatch, or include_pair=False to remove
its recorded checks. These are different changes and have different meanings.

The pair is derived from the wiring: A's and B's faces sit on the same nets.
The mating finding is one finding, seen from both cabinets. A/UNRELATED and
UNCHECKED have no recorded coverage, which is not a pass, and UNUSED's
contact checks are not applicable. Removing the pair does not make its
problem pass; its old results are no longer recorded.
"""
load("interfaces.star", "Mated")
wrong_key = config("wrong_key", bool, default = True)
include_pair = config("include_pair", bool, default = True)
End = Module("end.star")
Unused = Module("unused.star")
face = Mated("link")
def pair():
    if include_pair:
        End(name = "A", face = face, role = "plug", wrong_key = wrong_key)
        End(name = "B", face = face, role = "receptacle")
pair()
Unused(name = "UNUSED")
Component("UNCHECKED")
System(name = "VALIDATION-REVIEW")
