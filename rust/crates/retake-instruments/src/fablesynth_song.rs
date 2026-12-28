#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}

use crate::*;


// Drums via crate::drumx
pub fn kick(t: Trigger) -> Sound {
    let mut p = crate::drumx::kick_acoustic();
    crate::drumx::kick(t, crate::drumx::VoicePatch { level: 0.22, ..p })
}


pub fn snare(t: Trigger) -> Sound {
    let mut p = crate::drumx::snare_maple();
    crate::drumx::snare(t.clone(), crate::drumx::VoicePatch { level: 0.19, ..p })
}


pub fn clap(t: Trigger) -> Sound {
    let mut p = crate::drumx::clap_studio();
    crate::drumx::clap(t.clone(), crate::drumx::VoicePatch { level: 0.14, ..p })
}


pub fn hat(t: Trigger) -> Sound {
    let mut p = crate::drumx::hat_closed_crisp();
    crate::drumx::hat_closed(t, crate::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut p = crate::drumx::hat_open_wash();
    crate::drumx::hat_open(t, crate::drumx::VoicePatch { level: 0.13, ..p })
}


// FableSynth WT-1 voices (sharing one precomputed 6-table x 11-mip Bank)
pub fn wt_acid(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::acid_line();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.45, ..p }, bank)
}


pub fn wt_talkbox(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::talkbox_bass();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.50, ..p }, bank)
}


pub fn wt_twin_sky(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::twin_sky();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.78, ..p }, bank)
}


pub fn wt_velvet(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::velvet_pad();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.85, ..p }, bank)
}


pub fn wt_crystal(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::crystal_pluck();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.75, ..p }, bank)
}


pub fn wt_comb(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::harpsi_comb();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.85, ..p }, bank)
}


pub fn wt_sync(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::sync_lead();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.72, ..p }, bank)
}


pub fn wt_fm_bell(t: Trigger, bank: crate::fablesynth::Bank) -> Sound {
    let mut p = crate::fablesynth::fm_bell();
    crate::fablesynth::play_bank(t, crate::fablesynth::Patch { output_gain: 0.82, ..p }, bank)
}

