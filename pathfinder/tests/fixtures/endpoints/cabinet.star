ITF = config("ITF", Interface)
field = io(ITF)
PCB = Module("board.star")
board = PCB(name = "PCB", ITF = ITF, field = field)
