// Handwritten application code: stable across a channel or harness change.
use generated::plant_hal::{CommandTag, PlantHal, TemperatureTag};

fn control_tick(plant: &impl PlantHal) {
    let water = plant.temperature(TemperatureTag::T101).read();

    if water < celsius(5.0) {
        plant.command(CommandTag::Bat1Enable).write(false);
    }
}
