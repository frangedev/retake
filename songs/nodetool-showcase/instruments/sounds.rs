#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use retake_instruments::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}



// DRUMX voices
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
    retake_instruments::drumx::clap(t.clone(), retake_instruments::drumx::VoicePatch { level: 0.15, ..p })
}


pub fn hat(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::hat_closed_crisp();
    retake_instruments::drumx::hat_closed(t, retake_instruments::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::hat_open_wash();
    retake_instruments::drumx::hat_open(t, retake_instruments::drumx::VoicePatch { level: 0.13, ..p })
}


pub fn tom(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::tom_mid();
    retake_instruments::drumx::tom(t, retake_instruments::drumx::VoicePatch { level: 0.18, ..p })
}


pub fn crash(t: Trigger) -> Sound {
    let mut p = retake_instruments::drumx::crash_bronze();
    retake_instruments::drumx::crash(t, retake_instruments::drumx::VoicePatch { level: 0.12, ..p })
}


// MOOGX D voices
pub fn moog_bass(t: Trigger) -> Sound {
    let mut p = retake_instruments::moogx::funky_worm_bass();
    retake_instruments::moogx::play(t.clone(), retake_instruments::moogx::Patch { output_gain: 0.24, ..p })
}


pub fn moog_growl(t: Trigger) -> Sound {
    let mut p = retake_instruments::moogx::cp3_overload_growl();
    retake_instruments::moogx::play(t.clone(), retake_instruments::moogx::Patch { output_gain: 0.22, ..p })
}


// DXXX FM voices
pub fn epiano(t: Trigger) -> Sound {
    let mut p = retake_instruments::dxxx::epiano1();
    retake_instruments::dxxx::play(t.clone(), retake_instruments::dxxx::Patch { output_gain: 0.62, ..p })
}


pub fn fm_bell(t: Trigger) -> Sound {
    let mut p = retake_instruments::dxxx::tubular_bells();
    retake_instruments::dxxx::play(t.clone(), retake_instruments::dxxx::Patch { output_gain: 0.50, ..p })
}


// HammondX B-3 voices
pub fn b3_jazz(t: Trigger) -> Sound {
    let mut p = retake_instruments::hammondx::jimmy_jazz();
    retake_instruments::hammondx::play(t.clone(), retake_instruments::hammondx::Patch { output_gain: 0.22, ..p })
}


pub fn b3_shout(t: Trigger) -> Sound {
    let mut p = retake_instruments::hammondx::gospel_shout();
    retake_instruments::hammondx::play(t.clone(), retake_instruments::hammondx::Patch { output_gain: 0.20, ..p })
}


// JUNO-X 60 voices
pub fn juno_strings(t: Trigger) -> Sound {
    let mut p = retake_instruments::junox::warm_strings();
    retake_instruments::junox::play(t.clone(), retake_instruments::junox::Patch { output_gain: 0.26, ..p })
}


pub fn juno_pluck(t: Trigger) -> Sound {
    let mut p = retake_instruments::junox::synthwave_pluck();
    retake_instruments::junox::play(t.clone(), retake_instruments::junox::Patch { output_gain: 0.26, ..p })
}


// PROPHET-X 5 voices
pub fn prophet_brass(t: Trigger) -> Sound {
    let mut p = retake_instruments::prophetx::prophet_brass_78();
    retake_instruments::prophetx::play(t.clone(), retake_instruments::prophetx::Patch { output_gain: 0.24, ..p })
}


pub fn prophet_sync(t: Trigger) -> Sound {
    let mut p = retake_instruments::prophetx::sync_lead();
    retake_instruments::prophetx::play(t.clone(), retake_instruments::prophetx::Patch { output_gain: 0.26, ..p })
}


// CHOIRX voices
pub fn choir_aah(t: Trigger) -> Sound {
    let mut p = retake_instruments::choirx::cathedral_satb_aah();
    retake_instruments::choirx::play(t.clone(), retake_instruments::choirx::Patch { output_gain: 0.12, ..p })
}


pub fn choir_ooh(t: Trigger) -> Sound {
    let mut p = retake_instruments::choirx::nordic_ooh();
    retake_instruments::choirx::play(t.clone(), retake_instruments::choirx::Patch { output_gain: 0.12, ..p })
}


// STRATA (Grainy) voices
pub fn strata_horizon(t: Trigger) -> Sound {
    let mut p = retake_instruments::grainy::nordic_horizon();
    retake_instruments::grainy::play(t.clone(), retake_instruments::grainy::Patch { output_gain: 0.14, ..p })
}


pub fn strata_glass(t: Trigger) -> Sound {
    let mut p = retake_instruments::grainy::glass_cathedral();
    retake_instruments::grainy::play(t.clone(), retake_instruments::grainy::Patch { output_gain: 0.14, ..p })
}

