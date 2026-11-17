Sensor=Module('rtd.star')
sensor=Sensor(name='TT')
Component('card',ports={'1':sensor.rtd.p})
