"""The v0 quantity helpers. No dimensional arithmetic or conversion."""
load("@pf/_builtins", _mm = "mm", _mm2 = "mm2", _bar = "bar", _DN = "DN", _awg = "awg", _deg = "deg")
"""A length in millimetres; see the builtin `mm`."""
mm = _mm
"""A cross-section in square millimetres; see the builtin `mm2`."""
mm2 = _mm2
"""A pressure in bar; see the builtin `bar`."""
bar = _bar
"""A nominal pipe size; see the builtin `DN`."""
DN = _DN

"""A wire gauge in AWG; see the builtin `awg`."""
awg = _awg
"""An angle in degrees; see the builtin `deg`."""
deg = _deg
