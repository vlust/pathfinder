Field = interface(p = Net, n = Net)
external = io(Field, optional = True)
CabinetModule = Module("cabinet.star")
cabinet = CabinetModule(name = "CAB", ITF = Field, field = external)
