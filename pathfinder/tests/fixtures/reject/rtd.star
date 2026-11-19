load('interfaces.star','Rtd2Wire')
rtd=io(Rtd2Wire)
Component('sensor',ports={'1':rtd.p,'2':rtd.n})
