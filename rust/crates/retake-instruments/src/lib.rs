//! How Low instruments and the built-in synths they layer.

#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens)]

mod band;
mod builtins;
pub mod choirx;
mod common;
pub mod drumx;
pub mod dxxx;
pub mod fablesynth;
mod fablesynth_song;
mod fablesynth_tables;
pub mod grainy;
pub mod hammondx;
mod how_low;
mod how_low_kit;
pub mod junox;
mod kits;
pub mod moogx;
mod nodetool;
pub mod prophetx;

pub use band::Band;
pub use builtins::{play_builtin, play_builtin_with_banks, WithBuiltins};
pub use common::*;
pub use kits::{kit_for_folder, FableBand, HowLowBand, KitChoice, NodetoolBand};

pub use retake_engine::{Kit, Sound, SoundInfo, Trigger};

#[cfg(test)]
mod tests;
