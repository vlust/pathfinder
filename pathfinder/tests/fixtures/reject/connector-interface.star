load('interfaces.star','Rtd2Wire','DigitalOut24V')
load('@pf/generics.star', C = 'Connector')
C(name='A',ITF=Rtd2Wire,face=DigitalOut24V('face'),back=Rtd2Wire('back'),gender='male')
