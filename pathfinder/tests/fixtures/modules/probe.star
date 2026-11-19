load("//lib/interfaces.star", "Rtd2Wire")
rtd = io(Rtd2Wire)
tag = config("tag", str)
Component(name = "TT", ports = {"1": rtd.p, "2": rtd.n}, attributes = {"tag": tag}, aspects = {"part": Part(kind = "Pt100")})
