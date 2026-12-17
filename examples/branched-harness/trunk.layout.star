"""How W-TRUNK-1 is built: a cable per leg, each leaving the same
connector. Nothing crimps them together, so the legs stay separate sets of
conductors. Which conductor carries which field is the node's configured
pinout."""
load("@hardware/cables.star", "TwoCore05")
load("@hardware/ferrules.star", "FERRULE_05")

def leg(name, length, a, b = None):
    """One leg's cable from the controller connector's fields `a`, a node
    field to each, to its node connector's back, or to flying leads."""
    ends = {"a" + number: getattr(X1, a[field]) for field, number in node_pinout.items()}
    if b != None:
        ends |= {"b" + number: getattr(b, field) for field, number in node_pinout.items()}
    return TwoCore05(name, length = length, **ends)

leg("W-A", mm(900), {"p": "a_p", "n": "a_n"}, X2)
leg("W-B", mm(1300), {"p": "b_p", "n": "b_n"}, X3)

# A third leg is built and crimped into ferrules, and nothing has been landed
# on it yet. That is a fact about the harness, so its leads are exposed like
# the others rather than left out until someone connects them. Landing on
# nothing, no port finishes them, so the ferrules are stated.
w_s = leg("W-S", mm(1100), {"p": "s_p", "n": "s_n"})
FERRULE_05(w_s.b[node_pinout["p"]])
FERRULE_05(w_s.b[node_pinout["n"]])

bind(ctrl, X1.face)
bind(a, X2.face)
bind(b, X3.face)
bind(spare, w_s)
Harness(name = "W-TRUNK-1")
