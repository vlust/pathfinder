load('interfaces.star','Rtd2Wire','DigitalOut24V')
C=Module('@pf/generics/Connector.star')
C(name='A',ITF=Rtd2Wire,face=DigitalOut24V('face'),back=Rtd2Wire('back'),gender='male')
