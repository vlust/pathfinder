//! Handwritten stand sequence. Stable across any rewiring of the stand.
//!
//! Every name below is a *signal*: `<tag>.<role>`, resolved by the telemetry
//! mapping at build time. Move TT-101 to the other RTD channel, insert a
//! terminal in the EtherCAT chain, replace the relay with a VDB output:
//! this file does not change and does not need to be recompiled.

use stand1::signals::{FV_201, PT_101, TT_101, VV_202};
use pathfinder::rt::{Bar, Celsius};

pub async fn pressurise(to: Bar) -> Result<(), Abort> {
    VV_202.cmd.write(false).await?;            // can:0x21/out0 today; nobody here knows that
    FV_201.setpoint.write(to).await?;          // owned by PB-201 on plc-1
    FV_201.hysteresis.write(Bar(0.5)).await?;
    FV_201.enable.write(true).await?;

    loop {
        let p = PT_101.pressure.read().await?;  // ec:3/ch0 -> mA -> bar, composed by the mapping
        let t = TT_101.temperature.read().await?;
        if t < Celsius(-40.0) {
            FV_201.enable.write(false).await?;
            VV_202.cmd.write(true).await?;
            return Err(Abort::ColdTank(t));
        }
        if (p - to).abs() < Bar(0.5) {
            return Ok(());
        }
    }
}
