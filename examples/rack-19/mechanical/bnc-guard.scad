// A printed guard clipped under the front of a USB scope: a lip that
// stands out in front of its BNC sockets, and a cheek at each side, so a
// cable pulled sideways does not lever a socket. x across, y from the
// front to the back, z up, in mm; its back edge sits on the scope's front.
// Make the model after a change:
//   openscad -o bnc-guard.stl bnc-guard.scad
width = 142;
reach = 15;
lip = 3;
cheek = 4;
tall = 12;

union() {
    cube([width, reach, lip]);
    for (x = [0, width - cheek]) translate([x, 0, 0]) cube([cheek, reach, tall]);
}
