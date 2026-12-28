#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use retake_instruments::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}



// Drums via retake_instruments::drumx
pub fn kick(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::kick_acoustic();
    retake_instruments::drumx::kick(t, retake_instruments::drumx::VoicePatch { level: 0.22, ..p })
}


pub fn snare(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::snare_maple();
    retake_instruments::drumx::snare(t.clone(), retake_instruments::drumx::VoicePatch { level: 0.19, ..p })
}


pub fn clap(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::clap_studio();
    retake_instruments::drumx::clap(t.clone(), retake_instruments::drumx::VoicePatch { level: 0.14, ..p })
}


pub fn hat(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::hat_closed_crisp();
    retake_instruments::drumx::hat_closed(t, retake_instruments::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::hat_open_wash();
    retake_instruments::drumx::hat_open(t, retake_instruments::drumx::VoicePatch { level: 0.13, ..p })
}


// FableSynth WT-1 voices (sharing one precomputed 6-table x 11-mip Bank)
pub fn wt_acid(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::acid_line();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.45, ..p }, bank)
}


pub fn wt_talkbox(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::talkbox_bass();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.50, ..p }, bank)
}


pub fn wt_twin_sky(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::twin_sky();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.78, ..p }, bank)
}


pub fn wt_velvet(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::velvet_pad();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.85, ..p }, bank)
}


pub fn wt_crystal(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::crystal_pluck();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.75, ..p }, bank)
}


pub fn wt_comb(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::harpsi_comb();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.85, ..p }, bank)
}


pub fn wt_sync(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::sync_lead();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.72, ..p }, bank)
}


pub fn wt_fm_bell(t: Trigger, bank: retake_instruments::fablesynth::Bank) -> Sound {
    let mut p = retake_instruments::fablesynth::fm_bell();
    retake_instruments::fablesynth::play_bank(t, retake_instruments::fablesynth::Patch { output_gain: 0.82, ..p }, bank)
}

