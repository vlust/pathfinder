load('interfaces.star','DigitalOut24V')
Sensor=Module('rtd.star')
Sensor(name='TT',rtd=DigitalOut24V('coil'))
