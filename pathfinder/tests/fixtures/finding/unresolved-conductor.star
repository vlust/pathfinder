Sensor=Module('rtd.star')
sensor=Sensor(name='TT')
Component('card',pins={'1':sensor.rtd.p})
