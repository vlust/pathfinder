"""An ordinary module with two physical connectors on one potential."""
load("@hardware/electrical.star", "TestConnector4")
x = TestConnector4("X1")
TestConnector4("X2", p1 = x.p1)
