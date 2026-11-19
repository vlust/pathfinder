"""A housing with no terminated conductors: every cavity is spare, so all
contact checks are not applicable."""
load("@hardware/connectors.star", "demo_housing")
Housing = demo_housing("plug")
Housing("X", back1 = NotConnected(), back2 = NotConnected(), back3 = NotConnected(),
    back4 = NotConnected())
