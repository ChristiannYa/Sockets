pub mod player;
pub mod world;

pub const SIM_HZ: u32 = 60;

pub const TICK_DT_F32: f32 = 1.0 / SIM_HZ as f32;
pub const TICK_DT_F64: f64 = 1.0 / SIM_HZ as f64;

pub const SS_EVERY_TICKS: u8 = 3;
pub const SS_INTV_S: f64 = SS_EVERY_TICKS as f64 / SIM_HZ as f64;
