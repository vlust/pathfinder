# Features

Zener diode as a starting point. https://github.com/diodeinc/pcb/blob/main/docs/pages/spec.mdx 

- components can be defined for both electric and fluidic systems. There is no difference between them, and any component can have fluidic and electric connections
- connections can be made by defining nets explicitly and connecting it to the available connections of a component, or by passing another component connection directly into the connection parameter of another component, making the net generation explicit.
- Interfaces like in diodes pcb might also be very useful
- Components can have connections with a software channel defined. for example a temerature sensor component has a fluidic interface, where it can be attatched to a sensor position in a p&id, an electric interface consisting of a positive and negative rtd pin, and those are linked to a software signal. In my control software I can import the temeratre signal object, which gets compiled to the actual channel the sensor is attatched through the wiring harness (eg a beckhoff card and input). If the harness doesnt resolve to a real software channel there is an error. A 2 pin sensor interface has to trace to a 2 pin io module. maybe the type of interface could also be defined eg 2 wire rtd or something, not sure if thats helpful. The signal acts as an hal in the control software.
- Abstraction
  - modules can be abstracted similar to diodes pcb. For example there is a switching circuit i need for every battery i have in my system. The battery interface consists of an umbilical supply, dry contacts called switching lines, a CAN interface and power outputs. The switching lines are always controlled by a relay actuated by a beckhoff digital out. That way for every battery the switching line circuit can be created programatically with switching_line_circuit(battery) or something similar. I hope i can convey what im trying to achieve with that
- Rust as the evaluating language as its also a language with a wide reach making it possible to write control software on the edge and visualization libraries/user interfaces in the web. Also why I want starlark as a starting point.
- Compareison to HALs and also HDLs needd. I am dreaming of a system that can be both and more in a more native environment somehow

I think its clear im not sure how this is supposed to look like so im looking for some explorative examples to give this some structure and form some opinions on what I like and dont like. The point is not to get to something usable quick the examples can and should be from a dream world where anything is possible in some sense. I am trying to formulate a vision I have and not build a prduct yet. 
