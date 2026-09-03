//! The control law of PressureBangBang. Compiled into the plc-1 runtime.
//!
//! `Channels` and `Consumed` are generated from `PressureBangBang.star`:
//! the same declaration Pathfinder used to place this module in the device
//! space is the HAL this code is written against. Nothing here names a bus
//! address, a card, or a pin.

use pathfinder::rt::{Bar, Channels, Consumed, Step, Tick};

#[derive(Channels)]
#[pathfinder(module = "//control/PressureBangBang.star")]
pub struct Bb {
    pub setpoint: In<Bar>,
    pub hysteresis: In<Bar>,
    pub enable: In<bool>,
    pub state: Out<State>,
    pub cmd: Out<bool>,
    #[consumed]
    pub pv: Consumed<Bar>,
}

impl Step for Bb {
    fn step(&mut self, _t: Tick) {
        if !self.enable.get() {
            self.cmd.set(false);
            self.state.set(State::Off);
            return;
        }
        let (sp, h, pv) = (self.setpoint.get(), self.hysteresis.get(), self.pv.get());
        match pv {
            Some(pv) if pv < sp - h => { self.cmd.set(true);  self.state.set(State::Filling); }
            Some(pv) if pv > sp     => { self.cmd.set(false); self.state.set(State::Holding); }
            Some(_)                 => {}
            None                    => { self.cmd.set(false); self.state.set(State::Fault); } // pv stale
        }
    }
}
