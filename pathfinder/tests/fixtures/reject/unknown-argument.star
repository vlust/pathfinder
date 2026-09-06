load('interfaces.star','Rtd2Wire')
Sensor=Module('rtd.star')
Sensor(name='TT',rtd=Rtd2Wire('rtd'),typo=1)
