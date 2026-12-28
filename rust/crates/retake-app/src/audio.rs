//! Native miniaudio output plus a producer thread that runs the live mixer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use retake_mixer::{process_with_live, Controls, LaneSet, Mixer};

use crate::ffi::{self, RtAudio, RtStats};
use crate::midi::MidiInput;
use crate::synth::{MonitorSynth, PreparedBank};

pub const BLOCK: usize = 64;
const TARGET: u32 = 192;
const DEVICE: u32 = 64;

/// Shared native handle. The producer thread is the only waiter/writer.
struct SharedOut {
    raw: *mut RtAudio,
}

unsafe impl Send for SharedOut {}
unsafe impl Sync for SharedOut {}

impl SharedOut {
    fn open() -> Result<Self, String> {
        let offline = std::env::var("RETAKE_AUDIO").ok().as_deref() == Some("null");
        let raw = unsafe { ffi::rt_audio_open(TARGET, DEVICE, 1.0, if offline { 1 } else { 0 }) };
        if raw.is_null() {
            return Err("could not open the audio device".into());
        }
        Ok(Self { raw })
    }

    fn start(&self) -> Result<(), String> {
        let e = unsafe { ffi::rt_audio_start(self.raw) };
        if e != 0 {
            Err(format!("audio start failed ({e})"))
        } else {
            Ok(())
        }
    }

    fn stop(&self) {
        unsafe { ffi::rt_audio_stop(self.raw) }
    }

    fn wait(&self, min_frames: u32, timeout_us: u32) -> u64 {
        unsafe { ffi::rt_audio_wait(self.raw, min_frames, timeout_us) }
    }

    fn write(&self, samples: &[f32]) -> u64 {
        unsafe { ffi::rt_audio_write(self.raw, samples.as_ptr(), samples.len()) }
    }

    fn pull(&self, samples: &mut [f32]) {
        unsafe { ffi::rt_audio_pull(self.raw, samples.as_mut_ptr(), samples.len()) }
    }

    fn offline() -> bool {
        std::env::var("RETAKE_AUDIO").ok().as_deref() == Some("null")
    }

    fn stats(&self) -> RtStats {
        let mut s = RtStats::default();
        unsafe { ffi::rt_audio_stats(self.raw, &mut s) }
        s
    }

    fn device_name(&self) -> String {
        let mut buf = [0u8; 128];
        let n = unsafe { ffi::rt_audio_device_name(self.raw, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8_lossy(&buf[..n as usize]).into_owned()
    }

    fn lost(&self) -> bool {
        self.stats().lost != 0
    }

    fn reopen(&self) -> Result<(), String> {
        let e = unsafe { ffi::rt_audio_reopen(self.raw) };
        if e != 0 {
            Err(format!("audio reopen failed ({e})"))
        } else {
            Ok(())
        }
    }

    fn close(&mut self) {
        if !self.raw.is_null() {
            unsafe {
                ffi::rt_audio_stop(self.raw);
                ffi::rt_audio_close(self.raw);
            }
            self.raw = std::ptr::null_mut();
        }
    }
}

pub struct EngineHandle {
    pub controls: Arc<Controls>,
    pub sets: Sender<(u32, LaneSet)>,
    pub banks: Sender<PreparedBank>,
    pub live_lane: Arc<std::sync::atomic::AtomicU64>,
    pub monitor: Arc<AtomicBool>,
    pub stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    retired: Receiver<LaneSet>,
    retired_banks: Receiver<PreparedBank>,
    out: Option<SharedOut>,
    pub device_name: String,
    pub audio_ok: bool,
    pub error: String,
}

pub const NO_LANE: u64 = u64::MAX;

impl EngineHandle {
    pub fn start(controls: Arc<Controls>, device: &str, buffer_frames: u32) -> Self {
        let (set_tx, set_rx) = mpsc::channel();
        let (bank_tx, bank_rx) = mpsc::channel();
        let (retired_tx, retired_rx) = mpsc::sync_channel(8);
        let (retired_bank_tx, retired_bank_rx) = mpsc::sync_channel(4);
        let (ready_tx, ready_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let live_lane = Arc::new(std::sync::atomic::AtomicU64::new(NO_LANE));
        let monitor = Arc::new(AtomicBool::new(true));
        let stop_flag = stop.clone();
        let controls_audio = controls.clone();
        let live_audio = live_lane.clone();
        let monitor_audio = monitor.clone();
        let device = device.to_string();
        let join = thread::Builder::new()
            .name("retake-audio".into())
            .spawn(move || {
                // Open the device on this thread so Windows COM stays STA on the UI thread.
                match SharedOut::open() {
                    Ok(out) => {
                        if !device.is_empty() || buffer_frames != DEVICE {
                            let name = device.as_bytes();
                            let frames = buffer_frames.clamp(32, 512);
                            let target = frames.saturating_mul(3).max(64);
                            let _ = unsafe {
                                ffi::rt_audio_configure(
                                    out.raw,
                                    name.as_ptr(),
                                    name.len(),
                                    frames,
                                    target,
                                )
                            };
                        }
                        let raw = out.raw as usize;
                        let name = out.device_name();
                        let _ = ready_tx.send(Ok((raw, name)));
                        produce(
                            out,
                            controls_audio,
                            set_rx,
                            bank_rx,
                            retired_tx,
                            retired_bank_tx,
                            live_audio,
                            monitor_audio,
                            stop_flag,
                        );
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                    }
                }
            })
            .ok();
        match (join, ready_rx.recv()) {
            (Some(join), Ok(Ok((raw, name)))) => Self {
                controls,
                sets: set_tx,
                banks: bank_tx,
                live_lane,
                monitor,
                stop,
                join: Some(join),
                retired: retired_rx,
                retired_banks: retired_bank_rx,
                out: Some(SharedOut {
                    raw: raw as *mut RtAudio,
                }),
                device_name: name,
                audio_ok: true,
                error: String::new(),
            },
            (join, Ok(Err(err))) => Self {
                controls,
                sets: set_tx,
                banks: bank_tx,
                live_lane,
                monitor,
                stop,
                join,
                retired: retired_rx,
                retired_banks: retired_bank_rx,
                out: None,
                device_name: String::new(),
                audio_ok: false,
                error: err,
            },
            (join, _) => Self {
                controls,
                sets: set_tx,
                banks: bank_tx,
                live_lane,
                monitor,
                stop,
                join,
                retired: retired_rx,
                retired_banks: retired_bank_rx,
                out: None,
                device_name: String::new(),
                audio_ok: false,
                error: "could not start the audio thread".into(),
            },
        }
    }

    pub fn drain_retired(&self) {
        while self.retired.try_recv().is_ok() {}
        while self.retired_banks.try_recv().is_ok() {}
    }

    pub fn stats(&self) -> RtStats {
        self.out.as_ref().map(|o| o.stats()).unwrap_or_default()
    }

    pub fn configure(&mut self, device: &str, buffer_frames: u32) {
        let Some(out) = self.out.as_ref() else {
            return;
        };
        let name = device.as_bytes();
        let frames = buffer_frames.clamp(32, 512);
        let target = frames.saturating_mul(3).max(64);
        let err = unsafe {
            ffi::rt_audio_configure(out.raw, name.as_ptr(), name.len(), frames, target)
        };
        if err != 0 {
            self.error = format!("audio configure failed ({err})");
            return;
        }
        self.device_name = out.device_name();
        self.error.clear();
    }

    pub fn stats_line(&self) -> String {
        if !self.audio_ok {
            return if self.error.is_empty() {
                "audio: off".into()
            } else {
                format!("audio: {}", self.error)
            };
        }
        let s = self.stats();
        format!(
            "audio: {}  underruns {}  rate {}",
            if self.device_name.is_empty() {
                "default"
            } else {
                &self.device_name
            },
            s.underruns,
            s.device_rate
        )
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        if let Some(mut out) = self.out.take() {
            out.close();
        }
        self.drain_retired();
    }
}

fn produce(
    out: SharedOut,
    controls: Arc<Controls>,
    sets: Receiver<(u32, LaneSet)>,
    banks: Receiver<PreparedBank>,
    retired: mpsc::SyncSender<LaneSet>,
    retired_banks: mpsc::SyncSender<PreparedBank>,
    live_lane: Arc<std::sync::atomic::AtomicU64>,
    monitor: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    unsafe {
        ffi::rt_audio_realtime_thread(BLOCK as u32);
    }
    let mut mixer = Mixer::new(LaneSet::empty());
    let mut synth = MonitorSynth::new();
    let mut block = [0.0f32; BLOCK * 2];
    let mut live = [0.0f32; BLOCK * 2];
    let mut midi_msgs = [0u32; 64];
    let mut midi_times = [0u64; 64];
    let offline = SharedOut::offline();
    let pace_from = std::time::Instant::now();
    let mut paced_frames = 0u64;
    let _ = out.write(&block);
    let _ = out.write(&block);
    if out.start().is_err() {
        return;
    }
    while !stop.load(Ordering::Acquire) {
        while let Ok((slot, set)) = sets.try_recv() {
            let old = mixer.put_set(slot, set);
            let _ = retired.try_send(old);
        }
        while let Ok(bank) = banks.try_recv() {
            let old = synth.put_bank(bank);
            let _ = retired_banks.try_send(old);
        }
        if out.lost() {
            let _ = out.reopen();
            continue;
        }
        let n = MidiInput::poll_audio(&mut midi_msgs, &mut midi_times);
        for i in 0..n {
            let msg = crate::midi::MidiMsg::unpack(midi_msgs[i]);
            if msg.is_note_on() {
                synth.note_on(msg.d1, msg.d2);
            } else if msg.is_note_off() {
                synth.note_off(msg.d1);
            } else if msg.kind() == 0xb0 && msg.d1 == 64 {
                synth.set_sustain(msg.d2 >= 64);
            } else if msg.kind() == 0xb0 && (msg.d1 == 123 || msg.d1 == 120) {
                synth.all_off();
            } else if msg.kind() == 0xe0 {
                let bend = ((msg.d2 as i32) << 7 | msg.d1 as i32) - 8192;
                synth.set_bend(bend as f32 / 8192.0);
            }
        }
        if out.wait(BLOCK as u32, 100_000) < BLOCK as u64 {
            continue;
        }
        live.fill(0.0);
        if monitor.load(Ordering::Relaxed) {
            synth.mix_into(&mut live);
        }
        let armed = live_lane.load(Ordering::Relaxed);
        let lane = if armed == NO_LANE { None } else { Some(armed) };
        process_with_live(&mut mixer, &controls, lane, &live, &mut block);
        let _ = out.write(&block);
        if offline {
            let mut heard = [0.0f32; BLOCK * 2];
            out.pull(&mut heard);
            paced_frames += BLOCK as u64;
            let target = std::time::Duration::from_secs_f64(paced_frames as f64 / 48_000.0);
            let elapsed = pace_from.elapsed();
            if target > elapsed {
                thread::sleep(target - elapsed);
            }
        }
    }
    out.stop();
}
