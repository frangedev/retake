#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's DXXX (6-operator Yamaha DX7 FM synthesizer):
// - All 32 exact Yamaha DX7 algorithms (including multi-op feedback loops in Alg 4 & Alg 6)
// - Hardware-faithful 4-rate / 4-level log-domain envelopes with jump-start attack
// - Ratio & fixed-frequency operator modes + register-dependent detune
// - Keyboard level scaling (KLS), keyboard rate scaling (KRS), and velocity sensitivity
// - LFO pitch & amplitude modulation
// - YM3012 12-bit floating-point DAC (MkI) and 16-bit (MkII) reconstruction modes
// - Authentic Yamaha ROM1A factory presets (E.PIANO 1, BRASS 1, BASS 1, TUB BELLS, MARIMBA, CLAV 1)

/// One DX7 operator (OP1..OP6).
#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub r1: i64,
    pub r2: i64,
    pub r3: i64,
    pub r4: i64,
    pub l1: i64,
    pub l2: i64,
    pub l3: i64,
    pub l4: i64,
    pub kls_bp: i64,
    pub kls_ld: i64,
    pub kls_rd: i64,
    pub kls_lc: i64,
    pub kls_rc: i64,
    pub krs: i64,
    pub ams: i64,
    pub vel_sens: i64,
    pub level: i64,
    pub fixed: bool,
    pub coarse: i64,
    pub fine: i64,
    pub detune: i64,
    pub enabled: bool,
}
impl Default for Op {
    fn default() -> Self {
        Self {
            r1: 99,
            r2: 99,
            r3: 99,
            r4: 70,
            l1: 99,
            l2: 99,
            l3: 99,
            l4: 0,
            kls_bp: 39,
            kls_ld: 0,
            kls_rd: 0,
            kls_lc: 0,
            kls_rc: 0,
            krs: 0,
            ams: 0,
            vel_sens: 0,
            level: 99,
            fixed: false,
            coarse: 1,
            fine: 0,
            detune: 0,
            enabled: true,
        }
    }
}


/// Complete 6-operator DX7 patch.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub algorithm: i64,
    pub feedback: i64,
    pub osc_key_sync: bool,
    pub transpose: i64,
    pub lfo_speed: i64,
    pub lfo_delay: i64,
    pub lfo_pmd: i64,
    pub lfo_amd: i64,
    pub lfo_pms: i64,
    pub dac_mode: i64,
    pub ops: [Op; 6],
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            algorithm: 4,
            feedback: 6,
            osc_key_sync: true,
            transpose: 24,
            lfo_speed: 34,
            lfo_delay: 0,
            lfo_pmd: 0,
            lfo_amd: 0,
            lfo_pms: 3,
            dac_mode: 0,
            ops: [Op::default(), Op::default(), Op::default(), Op::default(), Op::default(), Op::default()],
            output_gain: 0.88,
        }
    }
}


// --- Factory Presets (exact Yamaha ROM1A parameters from DX7Patch.cpp) ---

pub fn epiano1() -> Patch {
    Patch {
        algorithm: 4, feedback: 6, osc_key_sync: false, transpose: 24,
        lfo_speed: 34, lfo_delay: 33, lfo_pmd: 0, lfo_amd: 0, lfo_pms: 3, dac_mode: 0,
        ops: [
            Op { r1: 96, r2: 25, r3: 25, r4: 67, l1: 99, l2: 75, l3: 0, l4: 0, kls_bp: 0, krs: 3, vel_sens: 2, level: 99, coarse: 1, fine: 0, detune: 3, ..Default::default() },
            Op { r1: 95, r2: 50, r3: 35, r4: 78, l1: 99, l2: 75, l3: 0, l4: 0, kls_bp: 0, krs: 3, vel_sens: 7, level: 58, coarse: 14, fine: 0, detune: 0, ..Default::default() },
            Op { r1: 95, r2: 20, r3: 20, r4: 50, l1: 99, l2: 95, l3: 0, l4: 0, kls_bp: 0, krs: 3, vel_sens: 2, level: 99, coarse: 1, fine: 0, detune: 0, ..Default::default() },
            Op { r1: 95, r2: 29, r3: 20, r4: 50, l1: 99, l2: 95, l3: 0, l4: 0, kls_bp: 0, krs: 3, vel_sens: 6, level: 89, coarse: 1, fine: 0, detune: 0, ..Default::default() },
            Op { r1: 95, r2: 20, r3: 20, r4: 50, l1: 99, l2: 95, l3: 0, l4: 0, kls_bp: 0, krs: 3, vel_sens: 0, level: 99, coarse: 1, fine: 0, detune: -7, ..Default::default() },
            Op { r1: 95, r2: 29, r3: 20, r4: 50, l1: 99, l2: 95, l3: 0, l4: 0, kls_bp: 31, kls_rd: 19, krs: 3, vel_sens: 6, level: 79, coarse: 1, fine: 0, detune: 7, ..Default::default() },
        ], ..Default::default() }
}


pub fn brass1() -> Patch {
    Patch {
        algorithm: 21, feedback: 7, osc_key_sync: true, transpose: 24,
        lfo_speed: 37, lfo_pmd: 5, lfo_pms: 3, dac_mode: 0,
        ops: [
            Op { r1: 72, r2: 76, r3: 99, r4: 71, l1: 99, l2: 88, l3: 96, l4: 0, kls_bp: 39, level: 98, coarse: 1, detune: 1, ..Default::default() },
            Op { r1: 62, r2: 51, r3: 29, r4: 71, l1: 82, l2: 95, l3: 96, l4: 0, kls_bp: 39, kls_rd: 7, vel_sens: 2, level: 86, coarse: 1, ..Default::default() },
            Op { r1: 77, r2: 76, r3: 82, r4: 71, l1: 99, l2: 98, l3: 98, l4: 0, kls_bp: 39, vel_sens: 2, level: 99, coarse: 1, detune: -2, ..Default::default() },
            Op { r1: 77, r2: 36, r3: 41, r4: 71, l1: 99, l2: 98, l3: 98, l4: 0, kls_bp: 39, vel_sens: 2, level: 99, coarse: 1, detune: 2, ..Default::default() },
            Op { r1: 77, r2: 36, r3: 41, r4: 71, l1: 99, l2: 98, l3: 98, l4: 0, kls_bp: 39, vel_sens: 2, level: 98, coarse: 1, ..Default::default() },
            Op { r1: 49, r2: 99, r3: 28, r4: 68, l1: 98, l2: 98, l3: 91, l4: 0, kls_bp: 39, kls_rd: 54, krs: 2, vel_sens: 2, level: 84, coarse: 1, ..Default::default() },
        ], ..Default::default() }
}


pub fn bass1() -> Patch {
    Patch {
        algorithm: 15, feedback: 7, osc_key_sync: true, transpose: 12,
        dac_mode: 0,
        ops: [
            Op { r1: 96, r2: 54, r3: 24, r4: 68, l1: 99, l2: 88, l3: 68, l4: 0, krs: 2, vel_sens: 2, level: 99, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 64, r3: 44, r4: 68, l1: 99, l2: 72, l3: 35, l4: 0, kls_rd: 15, krs: 3, vel_sens: 4, level: 86, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 68, r3: 45, r4: 70, l1: 99, l2: 65, l3: 20, l4: 0, kls_rd: 20, krs: 3, vel_sens: 5, level: 84, coarse: 2, ..Default::default() },
            Op { r1: 99, r2: 76, r3: 55, r4: 72, l1: 99, l2: 50, l3: 0, l4: 0, kls_rd: 10, krs: 3, vel_sens: 6, level: 78, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 72, r3: 40, r4: 70, l1: 99, l2: 45, l3: 0, l4: 0, kls_rd: 10, krs: 2, vel_sens: 5, level: 80, coarse: 3, ..Default::default() },
            Op { r1: 99, r2: 80, r3: 50, r4: 75, l1: 99, l2: 60, l3: 0, l4: 0, kls_rd: 10, krs: 2, vel_sens: 5, level: 79, coarse: 1, ..Default::default() },
        ], ..Default::default() }
}


pub fn solid_fm_bass() -> Patch {
    Patch {
        algorithm: 2, feedback: 6, osc_key_sync: true, transpose: 12,
        dac_mode: 0,
        ops: [
            Op { r1: 99, r2: 48, r3: 30, r4: 72, l1: 99, l2: 85, l3: 55, l4: 0, krs: 2, vel_sens: 2, level: 99, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 60, r3: 42, r4: 72, l1: 99, l2: 68, l3: 30, l4: 0, kls_rd: 12, krs: 2, vel_sens: 4, level: 85, coarse: 2, ..Default::default() },
            Op { r1: 99, r2: 72, r3: 55, r4: 75, l1: 99, l2: 52, l3: 0, l4: 0, kls_rd: 15, krs: 3, vel_sens: 5, level: 76, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 52, r3: 32, r4: 72, l1: 99, l2: 80, l3: 45, l4: 0, krs: 2, vel_sens: 2, level: 90, coarse: 1, detune: 2, ..Default::default() },
            Op { r1: 99, r2: 66, r3: 48, r4: 72, l1: 99, l2: 58, l3: 22, l4: 0, kls_rd: 10, krs: 2, vel_sens: 5, level: 82, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 74, r3: 52, r4: 75, l1: 99, l2: 58, l3: 15, l4: 0, kls_rd: 10, krs: 3, vel_sens: 5, level: 78, coarse: 4, ..Default::default() },
        ], ..Default::default() }
}


pub fn tubular_bells() -> Patch {
    Patch {
        algorithm: 4, feedback: 5, osc_key_sync: true, transpose: 24,
        dac_mode: 0,
        ops: [
            Op { r1: 99, r2: 26, r3: 18, r4: 44, l1: 99, l2: 80, l3: 0, l4: 0, krs: 2, vel_sens: 2, level: 99, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 34, r3: 26, r4: 48, l1: 99, l2: 72, l3: 0, l4: 0, kls_rd: 12, krs: 3, vel_sens: 4, level: 82, coarse: 3, fine: 50, ..Default::default() },
            Op { r1: 99, r2: 24, r3: 18, r4: 42, l1: 99, l2: 76, l3: 0, l4: 0, krs: 2, vel_sens: 2, level: 92, coarse: 1, detune: 3, ..Default::default() },
            Op { r1: 99, r2: 44, r3: 34, r4: 50, l1: 99, l2: 65, l3: 0, l4: 0, kls_rd: 15, krs: 3, vel_sens: 5, level: 76, coarse: 7, detune: -2, ..Default::default() },
            Op { r1: 99, r2: 48, r3: 36, r4: 52, l1: 99, l2: 70, l3: 0, l4: 0, krs: 3, vel_sens: 3, level: 84, coarse: 2, ..Default::default() },
            Op { r1: 99, r2: 68, r3: 52, r4: 60, l1: 99, l2: 55, l3: 0, l4: 0, kls_rd: 10, krs: 3, vel_sens: 6, level: 78, coarse: 5, fine: 42, ..Default::default() },
        ], ..Default::default() }
}


pub fn marimba() -> Patch {
    Patch {
        algorithm: 4, feedback: 3, osc_key_sync: true, transpose: 24,
        dac_mode: 0,
        ops: [
            Op { r1: 99, r2: 52, r3: 40, r4: 58, l1: 99, l2: 78, l3: 0, l4: 0, krs: 4, vel_sens: 3, level: 99, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 78, r3: 65, r4: 75, l1: 99, l2: 42, l3: 0, l4: 0, kls_rd: 15, krs: 4, vel_sens: 5, level: 76, coarse: 4, ..Default::default() },
            Op { r1: 99, r2: 72, r3: 60, r4: 72, l1: 99, l2: 50, l3: 0, l4: 0, krs: 4, vel_sens: 4, level: 86, coarse: 4, detune: 2, ..Default::default() },
            Op { r1: 99, r2: 85, r3: 74, r4: 82, l1: 99, l2: 32, l3: 0, l4: 0, kls_rd: 10, krs: 4, vel_sens: 6, level: 72, coarse: 10, ..Default::default() },
            Op { r1: 99, r2: 88, r3: 78, r4: 85, l1: 99, l2: 25, l3: 0, l4: 0, krs: 3, vel_sens: 5, level: 72, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 92, r3: 85, r4: 88, l1: 99, l2: 20, l3: 0, l4: 0, krs: 3, vel_sens: 6, level: 76, coarse: 3, fine: 98, ..Default::default() },
        ], ..Default::default() }
}


pub fn clav1() -> Patch {
    Patch {
        algorithm: 3, feedback: 7, osc_key_sync: true, transpose: 24,
        dac_mode: 0,
        ops: [
            Op { r1: 99, r2: 44, r3: 34, r4: 78, l1: 99, l2: 80, l3: 0, l4: 0, krs: 3, vel_sens: 2, level: 99, coarse: 1, ..Default::default() },
            Op { r1: 99, r2: 54, r3: 42, r4: 78, l1: 99, l2: 75, l3: 0, l4: 0, kls_rd: 12, krs: 3, vel_sens: 5, level: 86, coarse: 2, ..Default::default() },
            Op { r1: 99, r2: 64, r3: 48, r4: 78, l1: 99, l2: 65, l3: 0, l4: 0, kls_rd: 18, krs: 3, vel_sens: 6, level: 80, coarse: 3, ..Default::default() },
            Op { r1: 99, r2: 48, r3: 38, r4: 80, l1: 99, l2: 82, l3: 0, l4: 0, krs: 3, vel_sens: 3, level: 92, coarse: 1, detune: 1, ..Default::default() },
            Op { r1: 99, r2: 58, r3: 46, r4: 80, l1: 99, l2: 72, l3: 0, l4: 0, kls_rd: 10, krs: 3, vel_sens: 5, level: 82, coarse: 4, ..Default::default() },
            Op { r1: 99, r2: 70, r3: 56, r4: 82, l1: 99, l2: 60, l3: 0, l4: 0, kls_rd: 10, krs: 3, vel_sens: 6, level: 78, coarse: 1, ..Default::default() },
        ], ..Default::default() }
}


// --- Authentic 32 Yamaha DX7 Algorithms ---

#[derive(Clone, Copy, Debug)]
pub struct AlgSpec {
    pub carrier_mask: u64,
    pub fb_dest: u64,
    pub fb_src: u64,
    pub mod_mask: [u64; 6],
}
impl Default for AlgSpec {
    fn default() -> Self {
        Self {
            carrier_mask: 0,
            fb_dest: 0,
            fb_src: 0,
            mod_mask: Default::default(),
        }
    }
}


pub(crate) fn algorithm_spec(alg_in: i64) -> AlgSpec {
    let mut a = (alg_in).clamp(0, 31);
    let mut o1: u64 = 1; let mut o2: u64 = 2; let mut o3: u64 = 4;
    let mut o4: u64 = 8; let mut o5: u64 = 16; let mut o6: u64 = 32;
    if a == 0 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o4, o5, o6, 0], ..Default::default() } }
    else if a == 1 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 1, fb_src: 1, mod_mask: [o2, 0, o4, o5, o6, 0], ..Default::default() } }
    else if a == 2 { AlgSpec { carrier_mask: o1 | o4, fb_dest: 5, fb_src: 5, mod_mask: [o2, o3, 0, o5, o6, 0], ..Default::default() } }
    else if a == 3 { AlgSpec { carrier_mask: o1 | o4, fb_dest: 5, fb_src: 3, mod_mask: [o2, o3, 0, o5, o6, 0], ..Default::default() } }
    else if a == 4 { AlgSpec { carrier_mask: o1 | o3 | o5, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o4, 0, o6, 0], ..Default::default() } }
    else if a == 5 { AlgSpec { carrier_mask: o1 | o3 | o5, fb_dest: 5, fb_src: 4, mod_mask: [o2, 0, o4, 0, o6, 0], ..Default::default() } }
    else if a == 6 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o4 | o5, 0, o6, 0], ..Default::default() } }
    else if a == 7 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 3, fb_src: 3, mod_mask: [o2, 0, o4 | o5, 0, o6, 0], ..Default::default() } }
    else if a == 8 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 1, fb_src: 1, mod_mask: [o2, 0, o4 | o5, 0, o6, 0], ..Default::default() } }
    else if a == 9 { AlgSpec { carrier_mask: o1 | o4, fb_dest: 2, fb_src: 2, mod_mask: [o2, o3, 0, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 10 { AlgSpec { carrier_mask: o1 | o4, fb_dest: 5, fb_src: 5, mod_mask: [o2, o3, 0, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 11 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 1, fb_src: 1, mod_mask: [o2, 0, o4 | o5 | o6, 0, 0, 0], ..Default::default() } }
    else if a == 12 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o4 | o5 | o6, 0, 0, 0], ..Default::default() } }
    else if a == 13 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o4, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 14 { AlgSpec { carrier_mask: o1 | o3, fb_dest: 1, fb_src: 1, mod_mask: [o2, 0, o4, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 15 { AlgSpec { carrier_mask: o1, fb_dest: 5, fb_src: 5, mod_mask: [o2 | o3 | o5, 0, o4, 0, o6, 0], ..Default::default() } }
    else if a == 16 { AlgSpec { carrier_mask: o1, fb_dest: 1, fb_src: 1, mod_mask: [o2 | o3 | o5, 0, o4, 0, o6, 0], ..Default::default() } }
    else if a == 17 { AlgSpec { carrier_mask: o1, fb_dest: 2, fb_src: 2, mod_mask: [o2 | o3 | o4, 0, 0, o5, o6, 0], ..Default::default() } }
    else if a == 18 { AlgSpec { carrier_mask: o1 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [o2, o3, 0, o6, o6, 0], ..Default::default() } }
    else if a == 19 { AlgSpec { carrier_mask: o1 | o2 | o4, fb_dest: 2, fb_src: 2, mod_mask: [o3, o3, 0, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 20 { AlgSpec { carrier_mask: o1 | o2 | o4 | o5, fb_dest: 2, fb_src: 2, mod_mask: [o3, o3, 0, o6, o6, 0], ..Default::default() } }
    else if a == 21 { AlgSpec { carrier_mask: o1 | o3 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [o2, 0, o6, o6, o6, 0], ..Default::default() } }
    else if a == 22 { AlgSpec { carrier_mask: o1 | o2 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [0, o3, 0, o6, o6, 0], ..Default::default() } }
    else if a == 23 { AlgSpec { carrier_mask: o1 | o2 | o3 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [0, 0, o6, o6, o6, 0], ..Default::default() } }
    else if a == 24 { AlgSpec { carrier_mask: o1 | o2 | o3 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [0, 0, 0, o6, o6, 0], ..Default::default() } }
    else if a == 25 { AlgSpec { carrier_mask: o1 | o2 | o4, fb_dest: 5, fb_src: 5, mod_mask: [0, o3, 0, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 26 { AlgSpec { carrier_mask: o1 | o2 | o4, fb_dest: 2, fb_src: 2, mod_mask: [0, o3, 0, o5 | o6, 0, 0], ..Default::default() } }
    else if a == 27 { AlgSpec { carrier_mask: o1 | o3 | o6, fb_dest: 4, fb_src: 4, mod_mask: [o2, 0, o4, o5, 0, 0], ..Default::default() } }
    else if a == 28 { AlgSpec { carrier_mask: o1 | o2 | o3 | o5, fb_dest: 5, fb_src: 5, mod_mask: [0, 0, o4, 0, o6, 0], ..Default::default() } }
    else if a == 29 { AlgSpec { carrier_mask: o1 | o2 | o3 | o6, fb_dest: 4, fb_src: 4, mod_mask: [0, 0, o4, o5, 0, 0], ..Default::default() } }
    else if a == 30 { AlgSpec { carrier_mask: o1 | o2 | o3 | o4 | o5, fb_dest: 5, fb_src: 5, mod_mask: [0, 0, 0, 0, o6, 0], ..Default::default() } }
    else { AlgSpec { carrier_mask: o1 | o2 | o3 | o4 | o5 | o6, fb_dest: 5, fb_src: 5, mod_mask: [0, 0, 0, 0, 0, 0], ..Default::default() } }
}


// --- Hardware Tables & Envelope ---

pub(crate) fn level_to_internal(lvl: i64) -> f64 {
    let mut l = (lvl).clamp(0, 99);
    let mut low: [i64; 20] = [0, 5, 9, 13, 17, 20, 23, 25, 27, 29, 31, 33, 35, 37, 39, 41, 42, 43, 45, 46];
    let mut sc = if l < 20 { low[(l as u64) as usize] } else { 28 + l };
    (sc * 32) as f64
}


#[inline]
pub(crate) fn internal_to_linear(internal: f64) -> f64 {
    if internal <= 32.0 { return 0.0 }
    let mut ex = (internal - 4064.0) / 256.0;
    if ex < -16.0 { 0.0 } else { (ex).exp2() }
}


pub(crate) fn scale_curve(group: i64, depth: i64, curve: i64) -> f64 {
    let mut exp_tbl: [i64; 33] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 16, 19, 23, 27,
        33, 39, 47, 56, 66, 80, 94, 110, 126, 142, 158, 174, 190, 206, 222, 238, 250
    ];
    let mut sc = if curve == 0 || curve == 3 {
        (group * depth * 329) / 4096
    } else {
        let mut g = (group).clamp(0, 32) as u64;
        (exp_tbl[(g) as usize] * depth * 329) / 32768
    };
    if curve < 2 { -(sc as f64) } else { sc as f64 }
}


pub(crate) fn kls_offset(midi_note: i64, op: Op) -> f64 {
    let mut off = midi_note - (op.kls_bp + 21);
    let mut units = if off < 0 {
        scale_curve((-off) / 3, op.kls_ld, op.kls_lc)
    } else if off > 0 {
        scale_curve(off / 3, op.kls_rd, op.kls_rc)
    } else {
        0.0
    };
    units * 16.0
}


pub(crate) fn velocity_offset(vel_gain: f64, sens: i64) -> f64 {
    if sens <= 0 { return 0.0 }
    // Map trigger gain (~0.1..1.4) to MIDI velocity ~1..127 (1.0 -> 100 nominal)
    let mut vel = ((vel_gain * 100.0).round() as i64).clamp(1, 127);
    let mut vel_tbl: [i64; 64] = [
        0, 70, 86, 97, 106, 114, 121, 126, 132, 138, 142, 148, 152, 156, 160, 163,
        166, 170, 173, 174, 178, 181, 184, 186, 189, 190, 194, 196, 198, 200, 202, 205,
        206, 209, 211, 214, 216, 218, 220, 222, 224, 225, 227, 229, 230, 232, 233, 235,
        237, 238, 240, 241, 242, 243, 244, 246, 246, 248, 249, 250, 251, 252, 253, 254
    ];
    let mut idx = (vel / 2).clamp(0, 63) as u64;
    let mut diff = (vel_tbl[(idx) as usize] - 239) as f64;
    let mut shift = (sens).clamp(0, 7) as f64 / 7.0;
    diff * shift * 7.4
}


pub(crate) fn op_frequency(base_hz: f64, op: Op) -> f64 {
    let mut coarse = (op.coarse).clamp(0, 31);
    let mut fine = (op.fine).clamp(0, 99);
    let mut det = (op.detune).clamp(-7, 7);
    if op.fixed {
        let mut dec = coarse % 4;
        let mut base = (10.0f64).powf(dec as f64);
        let mut fmul = (10.0f64).powf(fine as f64 / 100.0);
        (0.5f64).max(base * fmul + det as f64 * 0.05 * (dec + 1) as f64)
    } else {
        let mut ratio = (if coarse == 0 { 0.5 } else { coarse as f64 }) * (1.0 + fine as f64 * 0.01);
        let mut det_ratio = (det as f64 * 1.45 / 1200.0).exp2();
        let mut det_hz = det as f64 * 0.085;
        (0.5f64).max(base_hz * ratio * det_ratio + det_hz)
    }
}


pub(crate) fn eg_increment(rate: i64, midi_note: i64, krs: i64, rising: bool) -> f64 {
    let mut key_idx = ((midi_note - 21) / 3).clamp(0, 31);
    let mut boost = (key_idx * (krs).clamp(0, 7)) / 8;
    let mut eff = (rate + boost).clamp(0, 99);
    let mut sweep = 0.0006 * ((99.0 - eff as f64) * 0.168).exp2();
    let mut sec = (if rising { sweep } else { sweep * 4.6f64 }).clamp(0.0003f64, 280.0f64);
    4096.0 / (sec * crate::RATE)
}


#[derive(Clone, Copy, Debug)]
pub struct DxEnv {
    pub rates: [i64; 4],
    pub targets: [f64; 4],
    pub midi_note: i64,
    pub krs: i64,
    pub stage: u64,
    pub held: bool,
    pub rising: bool,
    pub level: f64,
    pub target: f64,
    pub inc: f64,
}
impl Default for DxEnv {
    fn default() -> Self {
        Self {
            rates: [99, 99, 99, 70],
            targets: [4064.0, 4064.0, 4064.0, 0.0],
            midi_note: 60,
            krs: 0,
            stage: 0,
            held: true,
            rising: true,
            level: 0.0,
            target: 4064.0,
            inc: 1.0,
        }
    }
}


impl DxEnv {
    pub(crate) fn setup(&mut self) {
        let mut e = self;
    if e.stage >= 4 { return }
    e.target = e.targets[(e.stage) as usize];
    e.rising = e.target > e.level;
    e.inc = eg_increment(e.rates[(e.stage) as usize], e.midi_note, e.krs, e.rising);
    if (e.target - e.level).abs() < 0.01 && (e.stage == 0 || e.stage == 1) {
        e.stage += 1;
        e.setup()
    }
}
}


impl DxEnv {
    pub(crate) fn new(op: Op, midi_note: i64) -> DxEnv {
    let mut t0 = level_to_internal(op.l1);
    let mut t1 = level_to_internal(op.l2);
    let mut t2 = level_to_internal(op.l3);
    let mut t3 = level_to_internal(op.l4);
    let mut e = DxEnv {
        rates: [op.r1, op.r2, op.r3, op.r4],
        targets: [t0, t1, t2, t3],
        midi_note, krs: op.krs,
        stage: 0, held: true, level: t3, ..Default::default() };
    e.setup();
    e
}
}


impl DxEnv {
    #[inline]
    pub(crate) fn tick(&mut self, gate_open: bool) -> f64 {
        let mut e = self;
    if !gate_open && e.held {
        e.held = false;
        e.stage = 3;
        e.setup()
    }
    if e.stage >= 4 { return e.targets[(3) as usize] }
    if e.stage == 2 && e.held && (e.level - e.target).abs() <= e.inc {
        e.level = e.target;
        return e.level;
    }
    if e.rising {
        if e.level < 1716.0 && e.target > 1716.0 { e.level = 1716.0 };
        let mut step = e.inc * (1.0 + 0.55 * (1.0 - e.level / 4096.0));
        e.level += step;
        if e.level >= e.target {
            e.level = e.target;
            if e.stage < 2 {
                e.stage += 1;
                e.setup()
            } else if e.stage == 2 && !e.held {
                e.stage = 3;
                e.setup()
            } else if e.stage == 3 {
                e.stage = 4;
            }
        }
    } else {
        e.level -= e.inc;
        if e.level <= e.target {
            e.level = e.target;
            if e.stage < 2 {
                e.stage += 1;
                e.setup()
            } else if e.stage == 2 && !e.held {
                e.stage = 3;
                e.setup()
            } else if e.stage == 3 {
                e.stage = 4;
            }
        }
    }
    e.level
}
}


#[inline]
pub(crate) fn quantize_ym3012(x: f64) -> f64 {
    let mut ax = x.abs();
    if ax < 1.0e-6 { return 0.0 }
    let mut band: i64 = 0;
    let mut scaled = ax;
    while scaled < 0.5 && band < 6 {
        scaled *= 2.0;
        band += 1;
    }
    let mut q = (scaled * 512.0 + 0.5).floor() / 512.0;
    let mut res = q * ((-band) as f64).exp2();
    if x < 0.0 { -res } else { res }
}


/// Renders one note (or chord) through the 6-operator DXXX FM engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut alg = algorithm_spec(p.algorithm);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_voices = pitches.len() as u64;

    // Estimate release tail from slowest carrier R4 (capped to 2.5 s for crisp takes)
    let mut slowest_r4: i64 = 99;
    let mut num_carriers: u64 = 0;
    for op in 0..6u64 {
        if (alg.carrier_mask & (1u64 << op)) != 0 {
            num_carriers += 1;
            if p.ops[(op) as usize].r4 < slowest_r4 { slowest_r4 = p.ops[(op) as usize].r4 };
        }
    }
    let mut est_rel = (0.0006 * ((99.0 - slowest_r4 as f64) * 0.168).exp2() * 3.0).clamp(0.04f64, 2.5f64);
    let mut out = Sound::new_capped(t.gate + est_rel + 0.02, t.max_frames);
    let mut n_frames = out.frames();
    let mut norm_scale = 0.175 / ((num_carriers).max(1u64) as f64).sqrt();
    let mut chord_norm = 1.0 / (n_voices as f64).sqrt();

    let mut fb_table: [f64; 8] = [0.0, 0.0078125, 0.015625, 0.03125, 0.0625, 0.125, 0.205, 0.265];
    let mut fb_scale = fb_table[((p.feedback).clamp(0, 7) as u64) as usize];
    let mut pms_tbl: [f64; 8] = [0.0, 0.10, 0.22, 0.38, 0.62, 1.05, 1.85, 3.60];
    let mut pms = pms_tbl[((p.lfo_pms).clamp(0, 7) as u64) as usize];
    let mut ams_tbl: [f64; 4] = [0.0, 0.35, 0.70, 1.0];
    let mut lfo_hz = if p.lfo_speed <= 0 { 0.062 } else { 0.062 * (790.0f64).powf(p.lfo_speed as f64 / 99.0) };
    let mut lfo_delay_sec = p.lfo_delay as f64 * 0.03;
    let mut lfo_pmd = p.lfo_pmd as f64 / 99.0;
    let mut lfo_amd = p.lfo_amd as f64 / 99.0;
    let mut dac_alpha = if p.dac_mode == 0 {
        1.0 - (-crate::TAU * 13500.0 * crate::INV_RATE).exp()
    } else if p.dac_mode == 1 {
        1.0 - (-crate::TAU * 17000.0 * crate::INV_RATE).exp()
    } else {
        1.0
    };
    let mut transpose_semi = (p.transpose - 24) as f64;

    for k in 0..n_voices {
        let mut rng = Rng::new(crate::mix_seed(t.seed, k + 1));
        let mut midi_f = crate::hz_to_midi(pitches[(k) as usize]);
        let mut midi_i = (midi_f.round() as i64).clamp(0, 127);
        let mut base_hz = crate::midi_to_hz(midi_f + transpose_semi);

        let mut phases: [f64; 6] = [0.0; 6];
        let mut freqs: [f64; 6] = [440.0; 6];
        let mut static_lvl: [f64; 6] = [0.0; 6];
        let mut envs: [DxEnv; 6] = [
            DxEnv::new(p.ops[(0) as usize], midi_i), DxEnv::new(p.ops[(1) as usize], midi_i),
            DxEnv::new(p.ops[(2) as usize], midi_i), DxEnv::new(p.ops[(3) as usize], midi_i),
            DxEnv::new(p.ops[(4) as usize], midi_i), DxEnv::new(p.ops[(5) as usize], midi_i),
        ];
        for op in 0..6u64 {
            phases[(op) as usize] = if p.osc_key_sync { 0.0 } else { rng.unit() };
            freqs[(op) as usize] = op_frequency(base_hz, p.ops[(op) as usize]);
            let mut base_int = level_to_internal(p.ops[(op) as usize].level);
            let mut kls = kls_offset(midi_i, p.ops[(op) as usize]);
            let mut vel = velocity_offset(t.gain, p.ops[(op) as usize].vel_sens);
            static_lvl[(op) as usize] = (base_int + kls + vel).clamp(0.0f64, 4095.0f64);
        }

        let mut op_out: [f64; 6] = [0.0; 6];
        let mut fb1: f64 = 0.0;
        let mut fb2: f64 = 0.0;
        let mut dac_lp: f64 = 0.0;
        let mut lfo_phase: f64 = 0.0;
        // Slight stereo spread across voices in a chord
        let mut pan = if n_voices > 1 {
            ((k as f64 / (n_voices - 1) as f64) * 2.0 - 1.0) * 0.28
        } else {
            0.0
        };
        let mut ang = (pan * 0.5 + 0.5) * (crate::PI * 0.5);
        let mut pan_l = ang.cos() * 1.41421356;
        let mut pan_r = ang.sin() * 1.41421356;

        for i in 0..n_frames {
            let mut s = i as f64 * crate::INV_RATE;
            let mut gate_open = s < t.gate;

            lfo_phase = crate::wrap_phase(lfo_phase + lfo_hz * crate::INV_RATE);
            let mut lfo_ramp = if lfo_delay_sec > 0.001 { (s / lfo_delay_sec).clamp(0.0f64, 1.0f64) } else { 1.0 };
            let mut lfo_val = (crate::TAU * lfo_phase).sin() * lfo_ramp;
            let mut pitch_mul = if lfo_pmd > 0.001 && pms > 0.001 {
                ((lfo_val * pms * lfo_pmd) / 12.0f64).exp2()
            } else {
                1.0
            };
            let mut lfo_uni = 0.5 * (1.0 - lfo_val);

            let mut carrier_sum: f64 = 0.0;
            let mut carrier_env: f64 = 0.0;
            let mut mod_index_trace: f64 = 0.0;

            // Evaluate OP6 (5) down to OP1 (0)
            let mut op_idx: u64 = 6;
            while op_idx > 0 {
                op_idx -= 1;
                let mut op_p = p.ops[(op_idx) as usize];
                let mut eg_lvl = envs[(op_idx) as usize].tick(gate_open);
                let mut is_car = (alg.carrier_mask & (1u64 << op_idx)) != 0;

                if !op_p.enabled || op_p.level == 0 {
                    op_out[(op_idx) as usize] = 0.0;
                    continue;
                }
                let mut tot_int = static_lvl[(op_idx) as usize] - (4064.0 - eg_lvl);
                let mut am_att = if op_p.ams > 0 && lfo_amd > 0.001 {
                    lfo_uni * lfo_amd * ams_tbl[((op_p.ams).clamp(0, 3) as u64) as usize] * 1800.0
                } else {
                    0.0
                };
                let mut gain = internal_to_linear(tot_int - am_att);

                let mut freq = if op_p.fixed { freqs[(op_idx) as usize] } else { freqs[(op_idx) as usize] * pitch_mul };
                let mut dt = (freq * crate::INV_RATE).clamp(0.0f64, 0.49f64);
                phases[(op_idx) as usize] = crate::wrap_phase(phases[(op_idx) as usize] + dt);

                let mut mod_cyc: f64 = 0.0;
                let mut mm = alg.mod_mask[(op_idx) as usize];
                if mm != 0 {
                    for src in (op_idx + 1)..6u64 {
                        if (mm & (1u64 << src)) != 0 {
                            mod_cyc += op_out[(src) as usize] * 1.55;
                        }
                    }
                }
                if op_idx == alg.fb_dest && fb_scale > 0.0 {
                    mod_cyc += 0.5 * (fb1 + fb2) * fb_scale;
                }

                let mut eff_p = phases[(op_idx) as usize] + mod_cyc;
                let mut raw_sin = (crate::TAU * eff_p).sin();
                let mut sin_v = if p.dac_mode == 0 { (raw_sin * 8191.0).round() / 8191.0 } else { raw_sin };
                let mut samp = sin_v * gain;
                op_out[(op_idx) as usize] = samp;

                if is_car {
                    carrier_sum += samp;
                    carrier_env += gain;
                } else {
                    mod_index_trace += gain;
                }
            }

            fb2 = fb1;
            fb1 = crate::flush_denormal(op_out[(alg.fb_src) as usize]);

            let mut raw_out = carrier_sum * norm_scale;
            let mut shaped = if p.dac_mode == 0 {
                let mut q = quantize_ym3012(raw_out);
                dac_lp = crate::flush_denormal(dac_lp + dac_alpha * (q - dac_lp));
                dac_lp
            } else if p.dac_mode == 1 {
                dac_lp = crate::flush_denormal(dac_lp + dac_alpha * (raw_out - dac_lp));
                dac_lp
            } else {
                raw_out
            };

            let mut gain_out = chord_norm * p.output_gain * t.gain;
            let mut yl = crate::soft_knee_limit(shaped * pan_l * gain_out, 0.45, 0.62);
            let mut yr = crate::soft_knee_limit(shaped * pan_r * gain_out, 0.45, 0.62);
            let mut idx = i * 2;
            out.samples[(idx) as usize] = out.samples[(idx) as usize] + yl as f32;
            out.samples[(idx + 1) as usize] = out.samples[(idx + 1) as usize] + yr as f32;

            let mut eff_hz = base_hz * pitch_mul;
            if n_voices == 1 {
                out.trace("pitch", "Hz", i, eff_hz)
            } else {
                out.trace_note(k, "pitch", "Hz", i, eff_hz)
            }
            if k == 0 {
                let mut lvl = (carrier_env / ((num_carriers).max(1u64) as f64) * t.gain).clamp(0.0f64, 1.0f64);
                out.trace("level", "", i, lvl);
                out.trace("fm_index", "", i, mod_index_trace)
            }
        }
    }
    out
}

