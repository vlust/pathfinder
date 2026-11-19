"""One branched harness reaching three enclosures.

The controller cabinet holds every node circuit on one connector; the harness
splits them between its legs. Following one node's circuit shows the leg that
carries it and not the other, because nothing inside the harness joins them.

The third leg is built and connected to nothing yet, so the drawing shows it
running out to an end rather than pretending the harness has two legs.
"""
Enclosure = Module("enclosure.star")
Trunk = Module("trunk.star")

Node = interface(p = Net, n = Net)
Ctrl = interface(a_p = Net, a_n = Net, b_p = Net, b_n = Net, s_p = Net, s_n = Net)
NODE_PINOUT = {"p": "1", "n": "2"}
CTRL_PINOUT = {"a_p": "1", "a_n": "2", "b_p": "3", "b_n": "4", "s_p": "5", "s_n": "6"}

# Where the harness mates with each enclosure: this sheet makes the nets and
# passes them to both.
ctrl = Ctrl("ctrl")
node_a = Node("node_a")
node_b = Node("node_b")
Enclosure(name = "CTRL-1", tag = "CTRL-1", ITF = Ctrl, pinout = CTRL_PINOUT, link = ctrl)
Enclosure(name = "NODE-A", tag = "NODE-A", ITF = Node, pinout = NODE_PINOUT, link = node_a)
Enclosure(name = "NODE-B", tag = "NODE-B", ITF = Node, pinout = NODE_PINOUT, link = node_b)
Trunk(name = "W-TRUNK-1", CTRL = Ctrl, NODE = Node,
      ctrl_pinout = CTRL_PINOUT, node_pinout = NODE_PINOUT,
      ctrl = ctrl, a = node_a, b = node_b)
System(name = "BRANCHED-1")
