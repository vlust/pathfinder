- how do we manage a simpler electric interface for top level components like valves and sensors
- how can we have hirarchical sheets inside assemblies for order and less clutter
- what can we put in an activity bar at the bottom?
- are docs specific to that instance of component or generic for the class, so every check valve has the same doc or only every instance?
- Components should be defined in a parts library as they are then easier to reuse and update in a central place.
- parent connections should be more subtle like in kicad, where they arent so explicit as its cluttering, highlighting and navigation should take priority for tracing
- colors should only be blue and orange for mixed view. for pure electrical view, actual wire colors take precident, if they are defined, if not default color it is, not sure which one that would be
- improve dev experience for star files, no linting and typing errors
- we should be more explicit with pin allocations, check what zener has to say about this
- probably worth it to pack harness tooling inside seperate crate, called loom or somwthing, it is a very distince project, but maybe is to tightly integrated into the main pipeline, shouldnt be though as it only applies to specific assemblies
- should be ablt to represent splices a little better, how does rapid harness do it?
- connection table should be easier to use, just select a column to highlight the connection the links are currently very confusing, not sure the net view in the component details makes a lot of sense
- not sure what this means:
```
Route
No route section of SPLIT-HARNESS carries X2, so where it runs is not recorded.
```
- make splices look better
- ECAD button instead of loom, add bom, and validate view under ECAD?
- missing feature of labels on harness
- less strings in star designs, more real objects for pins and ports
- the scheme cable makes little sense as the cable is only visible in the tree but not in the grafic, why is that
-  Electrical connectivity view should not be doubled with the lens dorp down
- highlighting still feels chunky, should be smaller if sommmed out, but feels like it gets chunkier when zooming out
- what about open framing, so instead of closed modules for better organizations its just a fram around some components, which are in a module but they are rendered inside the drawing, not having to go a level deeper
- Harness overview should be a bundle, more looking like the ecad view in the overview. So instead of the nets i see the harness between cabinet and cabinet or whatever, with connectors split up and connections bundled into connectors, when crossing into a cabinet, i double click the harness to get inside and if i highlight a trace in a cabinet it also gets highlighted inside the harness when going back to overview.
- should the harness ovewrview bundle stuff above be just in the ECAD view? io would be bunled logical io in the native netlist pf view, which ECAD overview actually uses the harnesses, might be a more or less clean distinction, though it might get tough mixing different ECAD views like pcbs, cabinets, harnesses in the same visualizer, should ECAD vew be only used for individual assemblies?
- maybe have a kicad to pf symbol converter? Easy to create symbols then and convert existing symbols...
- expose("link", at = "X1.face") should not use strings
- object creation, name should come from object name if possible, like in zener
- add footprints for 38999 from footprint generator
