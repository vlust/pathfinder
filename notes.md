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
