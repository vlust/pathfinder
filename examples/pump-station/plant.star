"""Discharge pressure monitoring for two pump skids.

Open either pump, then Pressure. The two loops have their own field
instruments, cables and cabinet terminals. Both channels are on K2.
The incoming control supply and the pumps themselves are outside this study.
"""
load("@hardware/beckhoff.star", "EK1100", "EL3054", "EL9011")
load("@hardware/interfaces.star", "Loop420")

Pump = Module("pump.star")
Presentation(kind = "Pump monitoring", lens = ELECTRICAL)

positive, negative = Net("24 V"), Net("0 V")
coupler = EK1100("K1", us_p = positive, us_n = negative, up_p = positive, up_n = negative)
inputs = EL3054("K2", pc_24v = coupler.pc_24v, pc_0v = coupler.pc_0v)
endcap = EL9011("K3")

feed_loop = Loop420(p = inputs.supply1, n = inputs.in1)
return_loop = Loop420(p = inputs.supply2, n = inputs.in2)
feed = Pump("Feed", tag = "101", length = mm(4200), reading = feed_loop)
drain = Pump("Return", tag = "201", length = mm(5800), reading = return_loop)
Show(feed, inputs, feed_loop)
Show(drain, inputs, return_loop)
