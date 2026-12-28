//! C ABI of the native audio, MIDI, and desktop helpers.

use std::os::raw::c_float;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RtStats {
    pub callbacks: u64,
    pub frames_out: u64,
    pub position: u64,
    pub written: u64,
    pub underruns: u64,
    pub underrun_frames: u64,
    pub overloads: u64,
    pub late_callbacks: u64,
    pub max_gap_ns: u64,
    pub max_request: u64,
    pub output_delay_ns: u64,
    pub mark_latency_ns: u64,
    pub device_frames: u64,
    pub device_rate: u64,
    pub lost: u64,
    pub running: u64,
    pub device_latency_ns: u64,
}

#[repr(C)]
pub struct RtAudio {
    _private: [u8; 0],
}

#[allow(dead_code)]
extern "C" {
    pub fn rt_audio_open(
        target: u32,
        device_frames: u32,
        ceiling: c_float,
        offline: u32,
    ) -> *mut RtAudio;
    pub fn rt_audio_start(a: *mut RtAudio) -> i32;
    pub fn rt_audio_stop(a: *mut RtAudio);
    pub fn rt_audio_close(a: *mut RtAudio);
    pub fn rt_audio_reopen(a: *mut RtAudio) -> i32;
    pub fn rt_audio_wait(a: *mut RtAudio, min_frames: u32, timeout_us: u32) -> u64;
    pub fn rt_audio_write(a: *mut RtAudio, samples: *const c_float, len: usize) -> u64;
    pub fn rt_audio_pull(a: *mut RtAudio, out: *mut c_float, len: usize);
    pub fn rt_audio_mark(a: *mut RtAudio);
    pub fn rt_audio_stats(a: *mut RtAudio, s: *mut RtStats);
    pub fn rt_audio_realtime_thread(period_frames: u32) -> i32;
    pub fn rt_audio_device_name(a: *mut RtAudio, out: *mut u8, len: usize) -> u64;
    pub fn rt_audio_now_ns() -> u64;
    pub fn rt_audio_configure(
        a: *mut RtAudio,
        name: *const u8,
        len: usize,
        device_frames: u32,
        target_frames: u32,
    ) -> i32;

    pub fn rt_midi_open() -> i32;
    pub fn rt_midi_close();
    pub fn rt_midi_sources() -> u64;
    pub fn rt_midi_source_name(index: u64, out: *mut u8, len: usize) -> u64;
    pub fn rt_midi_set_source(name: *const u8, len: usize);
    pub fn rt_midi_poll(out: *mut u32, cap: usize) -> u64;
    pub fn rt_midi_poll_audio(msgs: *mut u32, cap: usize, times: *mut u64, tcap: usize) -> u64;
    pub fn rt_midi_poll_ui(msgs: *mut u32, cap: usize, times: *mut u64, tcap: usize) -> u64;
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
extern "C" {
    pub fn retake_gesture_less_motion() -> u64;
}
