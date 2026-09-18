"""A housing with no terminated conductors: all contact checks are not applicable."""
load("@hardware/connectors.star", "demo_housing")
Housing = demo_housing("plug")
Housing("X")
