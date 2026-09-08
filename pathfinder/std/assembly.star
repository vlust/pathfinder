"""Assembly declarations on the module being evaluated."""
load("@pf/_builtins", _Board = "Board", _Cabinet = "Cabinet", _Harness = "Harness", _Skid = "Skid", _Layout = "Layout")
Board = _Board
Cabinet = _Cabinet
Harness = _Harness
Skid = _Skid

# Where an assembly's hardware sits and how it is routed, as opposed to what it
# is connected to. See @pf/routing.star for the helpers that author one.
Layout = _Layout
