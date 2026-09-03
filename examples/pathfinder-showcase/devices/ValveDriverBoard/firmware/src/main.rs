//! VDB firmware. Handwritten part only; `hal.rs` is generated from
//! `../ValveDriverBoard.star` (see ../../../generated/vdb/hal.rs).
#![no_std]
#![no_main]

mod hal; // generated: channel table, pin map, object dictionary, codecs

use hal::{Channels, Cmd, Telemetry};

#[cortex_m_rt::entry]
fn main() -> ! {
    let mut ch = Channels::init(hal::NODE_ID); // pins and CAN come from the design, not from here

    loop {
        // Commands arrive already decoded and already routed to the right pin.
        for i in 0..4 {
            if let Some(on) = ch.out[i].take() {
                ch.out[i].drive(on); // Cmd<bool> knows it is PA{i}
            }
            ch.cur[i].publish(ch.cur[i].sample()); // Telemetry<Milliamps> knows it is PC{i} and OD 0x6401
        }
        ch.vbus.publish(ch.vbus.sample());
        ch.sync(); // one PDO exchange
    }
}
