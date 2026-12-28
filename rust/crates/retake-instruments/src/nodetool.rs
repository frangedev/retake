#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}

use crate::*;


// DRUMX voices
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
    crate::drumx::clap(t.clone(), crate::drumx::VoicePatch { level: 0.15, ..p })
}


pub fn hat(t: Trigger) -> Sound {
    let mut p = crate::drumx::hat_closed_crisp();
    crate::drumx::hat_closed(t, crate::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut p = crate::drumx::hat_open_wash();
    crate::drumx::hat_open(t, crate::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn tom(t: Trigger) -> Sound {
    let mut p = crate::drumx::tom_mid();
    crate::drumx::tom(t, crate::drumx::VoicePatch { level: 0.18, ..p })
}


pub fn crash(t: Trigger) -> Sound {
    let mut p = crate::drumx::crash_bronze();
    crate::drumx::crash(t, crate::drumx::VoicePatch { level: 0.12, ..p })
}


// MOOGX D voices
pub fn moog_bass(t: Trigger) -> Sound {
    let mut p = crate::moogx::funky_worm_bass();
    crate::moogx::play(t.clone(), crate::moogx::Patch { output_gain: 0.24, ..p })
}


pub fn moog_growl(t: Trigger) -> Sound {
    let mut p = crate::moogx::cp3_overload_growl();
    crate::moogx::play(t.clone(), crate::moogx::Patch { output_gain: 0.22, ..p })
}


// DXXX FM voices
pub fn epiano(t: Trigger) -> Sound {
    let mut p = crate::dxxx::epiano1();
    crate::dxxx::play(t.clone(), crate::dxxx::Patch { output_gain: 0.62, ..p })
}


pub fn fm_bell(t: Trigger) -> Sound {
    let mut p = crate::dxxx::tubular_bells();
    crate::dxxx::play(t.clone(), crate::dxxx::Patch { output_gain: 0.50, ..p })
}


// HammondX B-3 voices
pub fn b3_jazz(t: Trigger) -> Sound {
    let mut p = crate::hammondx::jimmy_jazz();
    crate::hammondx::play(t.clone(), crate::hammondx::Patch { output_gain: 0.22, ..p })
}


pub fn b3_shout(t: Trigger) -> Sound {
    let mut p = crate::hammondx::gospel_shout();
    crate::hammondx::play(t.clone(), crate::hammondx::Patch { output_gain: 0.20, ..p })
}


// JUNO-X 60 voices
pub fn juno_strings(t: Trigger) -> Sound {
    let mut p = crate::junox::warm_strings();
    crate::junox::play(t.clone(), crate::junox::Patch { output_gain: 0.26, ..p })
}


pub fn juno_pluck(t: Trigger) -> Sound {
    let mut p = crate::junox::synthwave_pluck();
    crate::junox::play(t.clone(), crate::junox::Patch { output_gain: 0.26, ..p })
}


// PROPHET-X 5 voices
pub fn prophet_brass(t: Trigger) -> Sound {
    let mut p = crate::prophetx::prophet_brass_78();
    crate::prophetx::play(t.clone(), crate::prophetx::Patch { output_gain: 0.24, ..p })
}


pub fn prophet_sync(t: Trigger) -> Sound {
    let mut p = crate::prophetx::sync_lead();
    crate::prophetx::play(t.clone(), crate::prophetx::Patch { output_gain: 0.26, ..p })
}


// CHOIRX voices
pub fn choir_aah(t: Trigger) -> Sound {
    let mut p = crate::choirx::cathedral_satb_aah();
    crate::choirx::play(t.clone(), crate::choirx::Patch { output_gain: 0.12, ..p })
}


pub fn choir_ooh(t: Trigger) -> Sound {
    let mut p = crate::choirx::nordic_ooh();
    crate::choirx::play(t.clone(), crate::choirx::Patch { output_gain: 0.12, ..p })
}


// STRATA (Grainy) voices
pub fn strata_horizon(t: Trigger) -> Sound {
    let mut p = crate::grainy::nordic_horizon();
    crate::grainy::play(t.clone(), crate::grainy::Patch { output_gain: 0.14, ..p })
}


pub fn strata_glass(t: Trigger) -> Sound {
    let mut p = crate::grainy::glass_cathedral();
    crate::grainy::play(t.clone(), crate::grainy::Patch { output_gain: 0.14, ..p })
}

