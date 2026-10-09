a=Net('a')
b=Line('b')
Component('X', pins={'a': a, 'b': b}, links=[link('a', 'b')])
