ITF = config("ITF", Interface)
field = io(ITF)
j1 = Component("J1", ports = {"1": field.p, "2": Net("spare")})
j2 = Component("J2", ports = {"1": field.n})
