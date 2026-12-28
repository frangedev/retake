//! The live graph. The UI thread writes `Controls` (atomics only); the audio thread owns
//! `Mixer` and calls `process`. Neither locks, and `process` does not allocate.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use crate::controls::{control_at, Control, LANE_CONTROL_COUNT, MAX_LANES, OFF_DB};
use crate::dsp::{
    Delay, Drive8x, HighPass, Limiter, Punch, Pump, Ramp, Reverb, Tilt, LIMITER_LATENCY,
    LIMITER_MARGIN_DB, SMOOTH_FRAMES,
};
use crate::inserts::Inserts;
use crate::mastering::Finishing;
use crate::measure::{db_to_gain, LoudnessMeter};
use crate::monitor::{BlockLevels, Monitor, RackMeters};
use crate::plate::PlateTank;
use crate::state::MixerState;

/// Dry rendered lanes of one take: interleaved stereo f32 at 48 kHz.
#[derive(Clone, Debug)]
pub struct LaneSet {
    pub frames: u64,
    pub lanes: Vec<Vec<f32>>,
    /// Start frames of kick hits, ascending. They drive the pump.
    pub kicks: Vec<u64>,
    /// Loudness match for A/B, in dB. 0 for no change.
    pub trim_db: f32,
}

impl LaneSet {
    pub fn empty() -> Self {
        Self {
            frames: 0,
            lanes: Vec::new(),
            kicks: Vec::new(),
            trim_db: 0.0,
        }
    }
}

/// Crossfade of seek, loop and A/B (10 ms).
pub const CROSSFADE_FRAMES: u64 = 480;
/// Fade of play and pause (5 ms).
const PLAY_FADE: u64 = 240;
pub(crate) const CHUNK: u64 = 64;
const MASTER_AT: u64 = MAX_LANES * LANE_CONTROL_COUNT;
const PARAMS: u64 = MASTER_AT + crate::controls::CONTROL_COUNT - LANE_CONTROL_COUNT;

/// Everything shared between the threads. f32 values travel as bits in u32 atomics.
/// Share one instance (for example in `Arc`).
pub struct Controls {
    pub(crate) monitor: Monitor,
    params: Vec<AtomicU32>,
    lane_count: AtomicU32,
    pub(crate) tempo: AtomicU32,
    playing: AtomicBool,
    seek_serial: AtomicU32,
    seek_frame: AtomicU64,
    loop_start: AtomicU64,
    loop_end: AtomicU64,
    slot: AtomicU32,
    position: AtomicU64,
    /// MAX_LANES lane peaks, then master left+right peak.
    peaks: Vec<AtomicU32>,
    momentary: AtomicU32,
    short_term: AtomicU32,
    integrated: AtomicU32,
    reduction: AtomicU32,
}

pub(crate) fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

pub(crate) fn take(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn param_index(lane: u64, control: Control) -> u64 {
    let i = control.index();
    if i >= LANE_CONTROL_COUNT {
        MASTER_AT + i - LANE_CONTROL_COUNT
    } else {
        lane.min(MAX_LANES - 1) * LANE_CONTROL_COUNT + i
    }
}

impl Controls {
    pub fn new() -> Self {
        let mut params = Vec::with_capacity(PARAMS as usize);
        for i in 0..PARAMS {
            let c = if i >= MASTER_AT {
                control_at(i - MASTER_AT + LANE_CONTROL_COUNT)
            } else {
                control_at(i % LANE_CONTROL_COUNT)
            };
            params.push(AtomicU32::new(c.spec().default.to_bits()));
        }
        let mut peaks = Vec::with_capacity((MAX_LANES + 1) as usize);
        for _ in 0..MAX_LANES + 1 {
            peaks.push(AtomicU32::new(0));
        }
        Self {
            monitor: Monitor::new(),
            params,
            lane_count: AtomicU32::new(0),
            tempo: AtomicU32::new(120.0f32.to_bits()),
            playing: AtomicBool::new(false),
            seek_serial: AtomicU32::new(0),
            seek_frame: AtomicU64::new(0),
            loop_start: AtomicU64::new(0),
            loop_end: AtomicU64::new(0),
            slot: AtomicU32::new(0),
            position: AtomicU64::new(0),
            peaks,
            momentary: AtomicU32::new(OFF_DB.to_bits()),
            short_term: AtomicU32::new(OFF_DB.to_bits()),
            integrated: AtomicU32::new(OFF_DB.to_bits()),
            reduction: AtomicU32::new(1.0f32.to_bits()),
        }
    }

    /// Sets one control. `lane` is the lane index (ignored for master controls).
    pub fn set(&self, lane: u64, control: Control, value: f32) {
        put(
            &self.params[param_index(lane, control) as usize],
            control.spec().clamp(value),
        );
    }

    pub fn get(&self, lane: u64, control: Control) -> f32 {
        take(&self.params[param_index(lane, control) as usize])
    }

    /// Writes every value of a state. `lane_ids` gives the lane order of the `LaneSet`.
    pub fn apply<S: AsRef<str>>(&self, state: &MixerState, lane_ids: &[S]) {
        let n = (lane_ids.len() as u64).min(MAX_LANES);
        for i in 0..crate::controls::CONTROL_COUNT {
            let control = control_at(i);
            if control.spec().scope == crate::controls::Scope::Master {
                self.set(0, control, state.value("", control));
            } else {
                for lane in 0..n {
                    self.set(lane, control, state.value(lane_ids[lane as usize].as_ref(), control));
                }
            }
        }
        self.lane_count.store(n as u32, Ordering::Release);
    }

    pub fn set_tempo(&self, bpm: f32) {
        put(&self.tempo, bpm.clamp(30.0, 400.0));
    }
    pub fn play(&self) {
        self.playing.store(true, Ordering::Release);
    }
    pub fn pause(&self) {
        self.playing.store(false, Ordering::Release);
    }
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Acquire)
    }

    pub fn seek(&self, frame: u64) {
        self.seek_frame.store(frame, Ordering::Relaxed);
        let _ = self.seek_serial.fetch_add(1, Ordering::Release);
    }

    /// Loops [start, end). Loops shorter than two crossfades are ignored; `clear_loop` turns it off.
    pub fn set_loop(&self, start: u64, end: u64) {
        self.loop_start.store(start, Ordering::Relaxed);
        self.loop_end.store(end, Ordering::Release);
    }

    pub fn clear_loop(&self) {
        self.loop_end.store(0, Ordering::Release);
    }

    /// A/B: 0 or 1. Crossfades at the same position.
    pub fn select_set(&self, slot: u32) {
        self.slot.store(slot, Ordering::Release);
    }

    /// Playback position in frames.
    pub fn position(&self) -> u64 {
        self.position.load(Ordering::Relaxed)
    }
    /// Post-fader peak (linear) of a lane, with decay.
    pub fn lane_peak(&self, lane: u64) -> f32 {
        take(&self.peaks[lane.min(MAX_LANES - 1) as usize])
    }
    pub fn master_peak(&self) -> f32 {
        take(&self.peaks[MAX_LANES as usize])
    }
    pub fn momentary_lufs(&self) -> f32 {
        take(&self.momentary)
    }
    pub fn short_term_lufs(&self) -> f32 {
        take(&self.short_term)
    }
    pub fn integrated_lufs(&self) -> f32 {
        take(&self.integrated)
    }
    /// Current limiter gain (1.0 = idle).
    pub fn limiter_gain(&self) -> f32 {
        take(&self.reduction)
    }

    pub fn monitor_rack(&self, active: bool) {
        self.monitor.enabled.store(active, Ordering::Release);
    }

    pub fn read_rack(&self, meters: &mut RackMeters) {
        crate::monitor::read_rack(&self.monitor, meters);
    }

    fn publish_master(&self, out: &[f32]) {
        let mut peak = 0.0f32;
        for x in out {
            peak = peak.max(x.abs());
        }
        let decay = 0.1f32.powf(out.len() as f32 / 96000.0);
        put(
            &self.peaks[MAX_LANES as usize],
            peak.max(take(&self.peaks[MAX_LANES as usize]) * decay),
        );
    }
}

impl Default for Controls {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
struct Strip {
    fx: Inserts,
    low_cut: HighPass,
    tilt: Tilt,
    punch: Punch,
    cut_hz: Ramp,
    cut_mix: Ramp,
    tone: Ramp,
    drive: Ramp,
    drive_l: Drive8x,
    drive_r: Drive8x,
    punch_amount: Ramp,
    gain: Ramp,
    pan_l: Ramp,
    pan_r: Ramp,
    pump: Ramp,
    space: Ramp,
    echo: Ramp,
    peak: f32,
}

impl Strip {
    fn new() -> Self {
        Self {
            fx: Inserts::default(),
            low_cut: HighPass::new(),
            tilt: Tilt::new(),
            punch: Punch::new(),
            cut_hz: Ramp::at(20.0),
            cut_mix: Ramp::at(0.0),
            tone: Ramp::at(0.0),
            drive: Ramp::at(0.0),
            drive_l: Drive8x::default(),
            drive_r: Drive8x::default(),
            punch_amount: Ramp::at(0.0),
            gain: Ramp::at(1.0),
            pan_l: Ramp::at(1.0),
            pan_r: Ramp::at(1.0),
            pump: Ramp::at(0.0),
            space: Ramp::at(0.0),
            echo: Ramp::at(0.0),
            peak: 0.0,
        }
    }
}

pub struct Mixer {
    set_a: LaneSet,
    set_b: LaneSet,
    strips: Vec<Strip>,
    pos: u64,
    old_pos: u64,
    slot: u32,
    old_slot: u32,
    fade: u64,
    play: Ramp,
    seen_seek: u32,
    pending_seek: Option<u64>,
    kick_at: u64,
    kick_slot: u32,
    kick_next_pos: u64,
    pump: Pump,
    pub(crate) keys: Vec<f32>,
    last_lanes: u64,
    last_live_lane: u64,
    pub(crate) fx: Inserts,
    pub(crate) plate: PlateTank,
    pub(crate) reverb: Reverb,
    delay: Delay,
    pub(crate) block: BlockLevels,
    monitoring: bool,
    finishing: Finishing,
    pub(crate) limiter: Limiter,
    meter: LoudnessMeter,
    master: Ramp,
    ceiling: Ramp,
    repeats: Ramp,
    room: Ramp,
    frame: u64,
    primed: bool,
    cur: Vec<u64>,
    old: Vec<u64>,
    cur_slot: Vec<u32>,
    old_slot_buf: Vec<u32>,
    mix_old: Vec<f32>,
    amp: Vec<f32>,
    duck: Vec<f32>,
    dry: Vec<f32>,
    to_space: Vec<f32>,
    to_echo: Vec<f32>,
}

impl Mixer {
    pub fn new(lanes: LaneSet) -> Self {
        let mut strips = Vec::with_capacity(MAX_LANES as usize);
        for _ in 0..MAX_LANES {
            strips.push(Strip::new());
        }
        Self {
            set_a: lanes,
            set_b: LaneSet::empty(),
            strips,
            keys: vec![0.0f32; ((MAX_LANES + 1) * CHUNK * 2) as usize],
            plate: PlateTank::new(),
            pos: 0,
            old_pos: 0,
            slot: 0,
            old_slot: 0,
            fade: 0,
            play: Ramp::at(0.0),
            seen_seek: 0,
            pending_seek: None,
            kick_at: 0,
            kick_slot: 0,
            kick_next_pos: 0,
            pump: Pump::new(),
            reverb: Reverb::new(),
            delay: Delay::new(),
            limiter: Limiter::new(),
            meter: LoudnessMeter::new(),
            master: Ramp::at(1.0),
            ceiling: Ramp::at(db_to_gain(-1.0 - LIMITER_MARGIN_DB)),
            repeats: Ramp::at(0.35),
            room: Ramp::at(1.8),
            frame: 0,
            primed: false,
            last_lanes: 0,
            last_live_lane: MAX_LANES,
            fx: Inserts::default(),
            block: BlockLevels::default(),
            monitoring: false,
            finishing: Finishing::default(),
            cur: vec![0u64; CHUNK as usize],
            old: vec![0u64; CHUNK as usize],
            cur_slot: vec![0u32; CHUNK as usize],
            old_slot_buf: vec![0u32; CHUNK as usize],
            mix_old: vec![0.0f32; CHUNK as usize],
            amp: vec![0.0f32; CHUNK as usize],
            duck: vec![0.0f32; CHUNK as usize],
            dry: vec![0.0f32; (CHUNK * 2) as usize],
            to_space: vec![0.0f32; (CHUNK * 2) as usize],
            to_echo: vec![0.0f32; (CHUNK * 2) as usize],
        }
    }

    /// Swaps a lane set in and hands the old one back, so it can be freed off the audio thread.
    /// Call it on the audio thread for the slot that is not playing (0 = A, 1 = B). O(1).
    pub fn put_set(&mut self, slot: u32, lanes: LaneSet) -> LaneSet {
        if slot == 0 {
            std::mem::replace(&mut self.set_a, lanes)
        } else {
            std::mem::replace(&mut self.set_b, lanes)
        }
    }

    pub fn latency_frames(&self) -> u64 {
        LIMITER_LATENCY
    }

    /// Starts playback without the fade-in (for offline rendering). Call before the first `process`.
    pub fn start_at(&mut self, c: &Controls, frame: u64) {
        self.jump_now(frame, c.is_playing());
    }

    fn jump_now(&mut self, frame: u64, playing: bool) {
        self.pos = frame;
        self.kick_next_pos = frame + 1;
        self.play = Ramp::at(if playing { 1.0 } else { 0.0 });
    }
}

fn slot_frames(frames_a: u64, frames_b: u64, slot: u32) -> u64 {
    if slot == 0 {
        frames_a
    } else {
        frames_b
    }
}

fn gain_of(c: &Controls, lane: u64, control: Control) -> f32 {
    let db = c.get(lane, control);
    if db <= OFF_DB + 1.0 {
        0.0
    } else {
        db_to_gain(db)
    }
}

fn read_params(m: &mut Mixer, c: &Controls, frames_a: u64, frames_b: u64) {
    let count = c.lane_count.load(Ordering::Acquire) as u64;
    let mut any_solo = false;
    for i in 0..count {
        if c.get(i, Control::Solo) >= 0.5 {
            any_solo = true;
        }
    }
    for i in 0..MAX_LANES {
        if i < count {
            m.strips[i as usize].fx.tune(c, i, !m.primed, count);
        }
        let audible = i < count
            && c.get(i, Control::Mute) < 0.5
            && (!any_solo || c.get(i, Control::Solo) >= 0.5);
        let gain = if audible {
            gain_of(c, i, Control::Level)
        } else {
            0.0
        };
        let pan = c.get(i, Control::Pan) / 100.0;
        // Constant power, unity in the center.
        let angle = (pan + 1.0) * std::f32::consts::PI / 4.0;
        let l = if pan == 0.0 {
            1.0
        } else {
            angle.cos() * 1.4142135
        };
        let r = if pan == 0.0 {
            1.0
        } else {
            angle.sin() * 1.4142135
        };
        let cut = c.get(i, Control::LowCut);
        m.strips[i as usize].gain.aim(gain, SMOOTH_FRAMES);
        m.strips[i as usize].pan_l.aim(l, SMOOTH_FRAMES);
        m.strips[i as usize].pan_r.aim(r, SMOOTH_FRAMES);
        m.strips[i as usize]
            .cut_mix
            .aim(if cut >= 20.0 { 1.0 } else { 0.0 }, SMOOTH_FRAMES);
        if cut >= 20.0 {
            m.strips[i as usize].cut_hz.aim(cut, SMOOTH_FRAMES);
        }
        m.strips[i as usize]
            .tone
            .aim(c.get(i, Control::Tone), SMOOTH_FRAMES);
        m.strips[i as usize]
            .drive
            .aim(c.get(i, Control::Drive) / 100.0, SMOOTH_FRAMES);
        m.strips[i as usize]
            .punch_amount
            .aim(c.get(i, Control::Punch) / 100.0, SMOOTH_FRAMES);
        m.strips[i as usize].pump.aim(
            c.get(i, Control::Pump) / 100.0 * c.get(0, Control::MasterPump) / 100.0,
            SMOOTH_FRAMES,
        );
        m.strips[i as usize]
            .space
            .aim(gain_of(c, i, Control::Space), SMOOTH_FRAMES);
        m.strips[i as usize]
            .echo
            .aim(gain_of(c, i, Control::Echo), SMOOTH_FRAMES);
    }
    m.finishing.tune(c, !m.primed);
    m.fx.tune(c, MAX_LANES, !m.primed, count);
    m.plate.mix.aim(c.get(0, Control::Plate) * 0.01, 1440);
    m.plate.aim_damp(c.get(0, Control::Damp));
    m.master
        .aim(gain_of(c, 0, Control::MasterLevel), SMOOTH_FRAMES);
    m.ceiling.aim(
        db_to_gain(c.get(0, Control::Ceiling) - LIMITER_MARGIN_DB),
        SMOOTH_FRAMES,
    );
    m.repeats
        .aim(c.get(0, Control::Repeats) / 100.0, SMOOTH_FRAMES);
    m.room.aim(c.get(0, Control::Reverb), SMOOTH_FRAMES);
    // A whole note is four beats.
    let frames = c.get(0, Control::EchoTime) * 4.0 * 60.0 / take(&c.tempo) * 48000.0;
    m.delay.aim(frames.round() as u64);

    let serial = c.seek_serial.load(Ordering::Acquire);
    if serial != m.seen_seek {
        m.seen_seek = serial;
        m.pending_seek = Some(c.seek_frame.load(Ordering::Relaxed));
    }
    let playing = c.is_playing();
    // Play after the end of the song starts again at the top.
    if playing
        && m.play.target == 0.0
        && m.play.cur == 0.0
        && m.pos >= slot_frames(frames_a, frames_b, m.slot)
    {
        m.pos = 0;
    }
    m.play
        .aim(if playing { 1.0 } else { 0.0 }, PLAY_FADE);

    if !m.primed {
        // First block: start at the set values instead of gliding to them.
        m.primed = true;
        for i in 0..MAX_LANES as usize {
            m.strips[i].gain.snap();
            m.strips[i].pan_l.snap();
            m.strips[i].pan_r.snap();
            m.strips[i].cut_mix.snap();
            m.strips[i].cut_hz.snap();
            m.strips[i].tone.snap();
            m.strips[i].drive.snap();
            let drive_on = m.strips[i].drive.cur > 0.0;
            m.strips[i].drive_l.snap(drive_on);
            m.strips[i].drive_r.snap(drive_on);
            m.strips[i].punch_amount.snap();
            m.strips[i].pump.snap();
            m.strips[i].space.snap();
            m.strips[i].echo.snap();
            let hz = m.strips[i].cut_hz.cur;
            let db = m.strips[i].tone.cur;
            m.strips[i].low_cut.tune(hz);
            m.strips[i].tilt.tune(db);
        }
        m.plate.mix.snap();
        m.plate.damp.snap();
        m.master.snap();
        m.ceiling.snap();
        m.repeats.snap();
        m.room.snap();
        m.reverb.tune(m.room.cur);
        m.delay.snap();
        m.slot = c.slot.load(Ordering::Acquire);
    }
}

fn kicks_from(set: &LaneSet, pos: u64) -> u64 {
    let mut lo = 0u64;
    let mut hi = set.kicks.len() as u64;
    while lo < hi {
        let mid = (lo + hi) / 2;
        if set.kicks[mid as usize] < pos {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Fills the per-frame read plan: positions, crossfade, play gain and pump.
fn plan_sets(
    m: &mut Mixer,
    c: &Controls,
    set_a: &LaneSet,
    frames_a: u64,
    set_b: &LaneSet,
    frames_b: u64,
    n: u64,
) {
    let loop_end = c.loop_end.load(Ordering::Acquire);
    let loop_start = c.loop_start.load(Ordering::Relaxed);
    let want = c.slot.load(Ordering::Acquire);
    let looping =
        loop_end >= loop_start && loop_end - loop_start.min(loop_end) >= CROSSFADE_FRAMES * 2;
    for i in 0..n {
        let running = m.play.cur > 0.0 || m.play.target > 0.0;
        // One jump at a time: the next one waits for the running crossfade.
        if m.fade == 0 {
            if let Some(to) = m.pending_seek {
                m.old_pos = m.pos;
                m.old_slot = m.slot;
                m.pos = to;
                m.pending_seek = None;
                if running {
                    m.fade = CROSSFADE_FRAMES;
                }
            } else if want != m.slot {
                m.old_pos = m.pos;
                m.old_slot = m.slot;
                m.slot = want;
                if running {
                    m.fade = CROSSFADE_FRAMES;
                }
            } else if looping
                && running
                && m.pos >= loop_end
                && m.pos < loop_end + CROSSFADE_FRAMES + CHUNK
            {
                m.old_pos = m.pos;
                m.old_slot = m.slot;
                m.pos = loop_start;
                m.fade = CROSSFADE_FRAMES;
            }
        }
        let amp = m.play.next();
        m.amp[i as usize] = amp;
        m.cur[i as usize] = m.pos;
        m.old[i as usize] = m.old_pos;
        m.cur_slot[i as usize] = m.slot;
        m.old_slot_buf[i as usize] = m.old_slot;
        m.mix_old[i as usize] = m.fade as f32 / CROSSFADE_FRAMES as f32;
        if amp > 0.0 {
            if m.pos != m.kick_next_pos || m.slot != m.kick_slot {
                m.kick_at = if m.slot == 0 {
                    kicks_from(set_a, m.pos)
                } else {
                    kicks_from(set_b, m.pos)
                };
                m.kick_slot = m.slot;
            }
            let count = if m.slot == 0 {
                set_a.kicks.len() as u64
            } else {
                set_b.kicks.len() as u64
            };
            while m.kick_at < count {
                let at = if m.slot == 0 {
                    set_a.kicks[m.kick_at as usize]
                } else {
                    set_b.kicks[m.kick_at as usize]
                };
                if at > m.pos {
                    break;
                }
                if at == m.pos {
                    m.pump.kick();
                }
                m.kick_at += 1;
            }
        }
        m.duck[i as usize] = m.pump.next();
        if amp > 0.0 {
            let end = slot_frames(frames_a, frames_b, m.slot);
            if m.pos < end {
                m.pos += 1;
            }
            m.kick_next_pos = m.pos;
            m.old_pos += 1;
            if m.pos >= end
                && (!looping || loop_end > end || m.pos >= loop_end + CROSSFADE_FRAMES + CHUNK)
                && m.play.target > 0.0
            {
                // End of the song (or past/unreachable loop end).
                c.pause();
                m.play.aim(0.0, PLAY_FADE);
            }
        }
        if m.fade > 0 {
            m.fade -= 1;
        }
    }
}

/// Capture all lanes before inserts, mute or solo. Selects set A/B per sample using
/// `cur_slot` and `old_slot` so A/B transitions are bit-identical across any block size.
fn capture(
    data_a: &[f32],
    data_b: &[f32],
    trim_a: f32,
    trim_b: f32,
    cur: &[u64],
    old: &[u64],
    cur_slot: &[u32],
    old_slot: &[u32],
    mix_old: &[f32],
    amp: &[f32],
    n: u64,
    buf: &mut [f32],
) {
    for i in 0..n as usize {
        let at = cur[i] * 2;
        let from = old[i] * 2;
        let use_a = cur_slot[i] == 0;
        let old_use_a = old_slot[i] == 0;
        for ch in 0..2u64 {
            let mut x = if use_a {
                if at + ch < data_a.len() as u64 {
                    data_a[(at + ch) as usize] * trim_a
                } else {
                    0.0f32
                }
            } else if at + ch < data_b.len() as u64 {
                data_b[(at + ch) as usize] * trim_b
            } else {
                0.0f32
            };
            if mix_old[i] > 0.0 {
                let y = if old_use_a {
                    if from + ch < data_a.len() as u64 {
                        data_a[(from + ch) as usize] * trim_a
                    } else {
                        0.0f32
                    }
                } else if from + ch < data_b.len() as u64 {
                    data_b[(from + ch) as usize] * trim_b
                } else {
                    0.0f32
                };
                x += mix_old[i] * (y - x);
            }
            buf[i * 2 + ch as usize] = x * amp[i];
        }
    }
}

fn run_strip(
    s: &mut Strip,
    keys: &[f32],
    lane: u64,
    duck: &[f32],
    frame: u64,
    n: u64,
    dry: &mut [f32],
    space: &mut [f32],
    echo: &mut [f32],
) {
    let source = ((lane + 1) * CHUNK * 2) as usize;
    for i in 0..n as usize {
        let mut l = keys[source + i * 2];
        let mut r = keys[source + i * 2 + 1];
        let tick = (frame + i as u64) % 16 == 0;
        // Low cut.
        let hz = s.cut_hz.next();
        if tick {
            s.low_cut.tune(hz);
        }
        let cut = s.cut_mix.next();
        let hl = s.low_cut.left(l);
        let hr = s.low_cut.right(r);
        if cut > 0.0 {
            l += cut * (hl - l);
            r += cut * (hr - r);
        }
        // Tone.
        let db = s.tone.next();
        if tick {
            s.tilt.tune(db);
        }
        l = s.tilt.left(l);
        r = s.tilt.right(r);
        // Drive (8x HIIR + ADAA1, exact bypass at d == 0).
        let d = s.drive.next();
        l = s.drive_l.step(l, d);
        r = s.drive_r.step(r, d);
        s.fx.comp.prepare_key();
        let key = (s.fx.comp.key * CHUNK * 2) as usize;
        let okey = (s.fx.comp.old_key * CHUNK * 2) as usize;
        let (fl, fr) = s.fx.step(
            l,
            r,
            keys[key + i * 2],
            keys[key + i * 2 + 1],
            keys[okey + i * 2],
            keys[okey + i * 2 + 1],
        );
        l = fl;
        r = fr;
        // Punch.
        let g = s.punch.gain(l.abs().max(r.abs()), s.punch_amount.next());
        // Level, pan, pump.
        let level = s.gain.next() * g * (1.0 - s.pump.next() * duck[i]);
        l = l * level * s.pan_l.next();
        r = r * level * s.pan_r.next();
        let peak = l.abs().max(r.abs());
        if peak > s.peak {
            s.peak = peak;
        }
        let sp = s.space.next();
        let ec = s.echo.next();
        dry[i * 2] += l;
        dry[i * 2 + 1] += r;
        space[i * 2] += l * sp;
        space[i * 2 + 1] += r * sp;
        echo[i * 2] += l * ec;
        echo[i * 2 + 1] += r * ec;
    }
}

pub(crate) fn run_chunk_sets(
    m: &mut Mixer,
    c: &Controls,
    set_a: &LaneSet,
    frames_a: u64,
    set_b: &LaneSet,
    frames_b: u64,
    live_lane: Option<u64>,
    live: &[f32],
    out: &mut [f32],
) {
    let n = out.len() as u64 / 2;
    plan_sets(m, c, set_a, frames_a, set_b, frames_b, n);
    for i in 0..(n * 2) as usize {
        m.dry[i] = 0.0;
        m.to_space[i] = 0.0;
        m.to_echo[i] = 0.0;
    }
    let trim_a = db_to_gain(set_a.trim_db);
    let trim_b = db_to_gain(set_b.trim_db);
    let lanes = MAX_LANES.min((set_a.lanes.len() as u64).max(set_b.lanes.len() as u64));
    if lanes < m.last_lanes {
        for lane in lanes..m.last_lanes {
            let base = ((lane + 1) * CHUNK * 2) as usize;
            for i in 0..(CHUNK * 2) as usize {
                m.keys[base + i] = 0.0;
            }
        }
    }
    if m.last_live_lane < MAX_LANES
        && m.last_live_lane >= lanes
        && live_lane != Some(m.last_live_lane)
    {
        let base = ((m.last_live_lane + 1) * CHUNK * 2) as usize;
        for i in 0..(CHUNK * 2) as usize {
            m.keys[base + i] = 0.0;
        }
    }
    for lane in 0..lanes {
        let data_a: &[f32] = if (lane as usize) < set_a.lanes.len() {
            &set_a.lanes[lane as usize]
        } else {
            &[]
        };
        let data_b: &[f32] = if (lane as usize) < set_b.lanes.len() {
            &set_b.lanes[lane as usize]
        } else {
            &[]
        };
        let base = ((lane + 1) * CHUNK * 2) as usize;
        capture(
            data_a,
            data_b,
            trim_a,
            trim_b,
            &m.cur,
            &m.old,
            &m.cur_slot,
            &m.old_slot_buf,
            &m.mix_old,
            &m.amp,
            n,
            &mut m.keys[base..base + (n * 2) as usize],
        );
        if live_lane == Some(lane) && live.len() as u64 >= n * 2 {
            for i in 0..(n * 2) as usize {
                m.keys[base + i] += live[i];
            }
        }
    }
    let extra_live: Option<u64> = if let Some(ll) = live_lane {
        if ll >= lanes && ll < MAX_LANES {
            let base = ((ll + 1) * CHUNK * 2) as usize;
            if live.len() as u64 >= n * 2 {
                for i in 0..(n * 2) as usize {
                    m.keys[base + i] = live[i];
                }
            } else {
                for i in 0..(n * 2) as usize {
                    m.keys[base + i] = 0.0;
                }
            }
            Some(ll)
        } else {
            None
        }
    } else {
        None
    };
    for lane in 0..lanes {
        let (strips, keys, duck, dry, to_space, to_echo) = (
            &mut m.strips,
            &m.keys,
            &m.duck,
            &mut m.dry,
            &mut m.to_space,
            &mut m.to_echo,
        );
        run_strip(
            &mut strips[lane as usize],
            keys,
            lane,
            duck,
            m.frame,
            n,
            &mut dry[..(n * 2) as usize],
            &mut to_space[..(n * 2) as usize],
            &mut to_echo[..(n * 2) as usize],
        );
    }
    if let Some(ll) = extra_live {
        let (strips, keys, duck, dry, to_space, to_echo) = (
            &mut m.strips,
            &m.keys,
            &m.duck,
            &mut m.dry,
            &mut m.to_space,
            &mut m.to_echo,
        );
        run_strip(
            &mut strips[ll as usize],
            keys,
            ll,
            duck,
            m.frame,
            n,
            &mut dry[..(n * 2) as usize],
            &mut to_space[..(n * 2) as usize],
            &mut to_echo[..(n * 2) as usize],
        );
    }
    m.last_lanes = lanes;
    m.last_live_lane = extra_live.unwrap_or(MAX_LANES);
    for i in 0..n as usize {
        let room = m.room.next();
        // Often, so that a short ramp still moves the room in small steps.
        if (m.frame + i as u64) % 16 == 0 {
            m.reverb.tune(room);
            m.plate.tune(room);
        }
        let blend = m.plate.mix.next();
        let sl = m.to_space[i * 2];
        let sr = m.to_space[i * 2 + 1];
        let (mut vl, mut vr) = if blend < 1.0 {
            m.reverb.step(sl, sr)
        } else {
            m.reverb.step(0.0, 0.0)
        };
        let (pl, pr) = if blend > 0.0 {
            m.plate.step(0.5 * (sl + sr))
        } else {
            m.plate.step(0.0)
        };
        if blend == 1.0 {
            vl = pl;
            vr = pr;
        } else if blend > 0.0 {
            vl += blend * (pl - vl);
            vr += blend * (pr - vr);
        }
        let (el, er) = m.delay.step(m.to_echo[i * 2], m.to_echo[i * 2 + 1], m.repeats.next());
        let gain = m.master.next();
        let l = (m.dry[i * 2] + vl + el) * gain;
        let r = (m.dry[i * 2 + 1] + vr + er) * gain;
        m.fx.comp.prepare_key();
        let key = (m.fx.comp.key * CHUNK * 2) as usize + i * 2;
        let okey = (m.fx.comp.old_key * CHUNK * 2) as usize + i * 2;
        let (fl, fr) = m.fx.step(
            l,
            r,
            m.keys[key],
            m.keys[key + 1],
            m.keys[okey],
            m.keys[okey + 1],
        );
        let (ml, mr) = m.finishing.step(fl, fr);
        let (ol, or) = m.limiter.step(ml, mr, m.ceiling.next());
        if m.monitoring {
            m.block.comp = m.block.comp.min(m.fx.comp.gr);
            m.block.clip = m.block.clip.min(m.finishing.gr);
            m.block.finish_in = m.block.finish_in.max(fl.abs().max(fr.abs()));
            m.block.limiter_in = m.block.limiter_in.max(ml.abs().max(mr.abs()));
            m.block.send = m.block.send.max(sl.abs().max(sr.abs()));
            m.block.wet = m.block.wet.max(vl.abs().max(vr.abs()));
        }
        m.meter.push(ol, or);
        out[i * 2] = ol;
        out[i * 2 + 1] = or;
    }
    m.frame += n;
}

/// Renders the next `out.len() / 2` frames of interleaved stereo. Any block size.
pub fn process(m: &mut Mixer, c: &Controls, out: &mut [f32]) {
    process_with_live(m, c, None, &[], out);
}

/// Renders the next `out.len() / 2` frames, injecting interleaved stereo `live` into `live_lane`
/// before its track effects, inserts, mute/solo, fader, sends, and master chain.
pub fn process_with_live(
    m: &mut Mixer,
    c: &Controls,
    live_lane: Option<u64>,
    live: &[f32],
    out: &mut [f32],
) {
    m.monitoring = c.monitor.enabled.load(Ordering::Acquire);
    m.block = BlockLevels::default();
    let set_a = std::mem::replace(&mut m.set_a, LaneSet::empty());
    let set_b = std::mem::replace(&mut m.set_b, LaneSet::empty());
    read_params(m, c, set_a.frames, set_b.frames);
    let frames = out.len() as u64 / 2;
    let mut done = 0u64;
    while done < frames {
        let n = CHUNK.min(frames - done);
        let slice_live: &[f32] = if live_lane.is_some() && live.len() as u64 >= (done + n) * 2 {
            &live[(done * 2) as usize..((done + n) * 2) as usize]
        } else {
            &[]
        };
        run_chunk_sets(
            m,
            c,
            &set_a,
            set_a.frames,
            &set_b,
            set_b.frames,
            live_lane,
            slice_live,
            &mut out[(done * 2) as usize..((done + n) * 2) as usize],
        );
        done += n;
    }
    m.set_a = set_a;
    m.set_b = set_b;
    if m.monitoring {
        c.monitor.publish(m, out);
    } else if c.monitor.end.load(Ordering::Relaxed) != 0 {
        c.monitor.end.store(0, Ordering::Release);
    }
    publish(m, c, frames);
    c.publish_master(out);
}

/// Primes an offline mixer once against static `Controls` before streaming chunks via `run_chunk_sets`.
pub(crate) fn prime_borrowed(m: &mut Mixer, c: &Controls, total_frames: u64) {
    m.monitoring = false;
    read_params(m, c, total_frames, 0);
}

/// Offline borrowed-set renderer for an already-primed mixer (no per-chunk `read_params` or cloning).
pub(crate) fn process_borrowed_primed(
    m: &mut Mixer,
    c: &Controls,
    lanes: &LaneSet,
    total_frames: u64,
    empty_set: &LaneSet,
    empty_live: &[f32],
    out: &mut [f32],
) {
    let frames = out.len() as u64 / 2;
    let mut done = 0u64;
    while done < frames {
        let n = CHUNK.min(frames - done);
        run_chunk_sets(
            m,
            c,
            lanes,
            total_frames,
            empty_set,
            0,
            None,
            empty_live,
            &mut out[(done * 2) as usize..((done + n) * 2) as usize],
        );
        done += n;
    }
}

fn publish(m: &mut Mixer, c: &Controls, frames: u64) {
    c.position.store(m.pos, Ordering::Relaxed);
    // Meters fall by about 20 dB per second.
    let decay = 0.1f32.powf(frames as f32 / 48000.0);
    for i in 0..MAX_LANES as usize {
        let v = m.strips[i].peak.max(take(&c.peaks[i]) * decay);
        put(&c.peaks[i], v);
        m.strips[i].peak = 0.0;
    }
    put(&c.momentary, m.meter.momentary);
    put(&c.short_term, m.meter.short_term);
    put(&c.integrated, m.meter.integrated);
    put(&c.reduction, m.limiter.reduction);
    m.limiter.reduction = 1.0;
}
