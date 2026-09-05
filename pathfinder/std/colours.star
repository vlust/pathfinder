"""A small deterministic conductor colour palette for the v0 fixtures."""
def iec_pair_colours(n):
    colours = ["WH", "BN", "GN", "YE", "GY", "PK", "BU", "RD", "BK", "VT"]
    return [colours[i % len(colours)] for i in range(n)]
