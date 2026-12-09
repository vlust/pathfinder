// A printed stand for a stack of USB scopes on a rack shelf: a plate with
// a rim that keeps the lowest scope from sliding off it. x across, y from
// the front to the back, z up, in mm. Make the model after a change:
//   openscad -o scope-stand.stl scope-stand.scad
width = 150;
depth = 100;
plate = 4;
rim = 6;
wall = 4;

union() {
    cube([width, depth, plate]);
    for (x = [0, width - wall]) translate([x, 0, 0]) cube([wall, depth, plate + rim]);
    for (y = [0, depth - wall]) translate([0, y, 0]) cube([width, wall, plate + rim]);
}
