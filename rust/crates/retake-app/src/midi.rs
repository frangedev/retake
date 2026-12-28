//! Hardware MIDI input through the native C rings.

use crate::ffi;

#[derive(Clone, Copy, Debug, Default)]
pub struct MidiMsg {
    pub status: u8,
    pub d1: u8,
    pub d2: u8,
}

impl MidiMsg {
    pub fn unpack(packed: u32) -> Self {
        Self {
            status: (packed & 0xff) as u8,
            d1: ((packed >> 8) & 0x7f) as u8,
            d2: ((packed >> 16) & 0x7f) as u8,
        }
    }

    pub fn kind(self) -> u8 {
        self.status & 0xf0
    }

    pub fn is_note_on(self) -> bool {
        self.kind() == 0x90 && self.d2 > 0
    }

    pub fn is_note_off(self) -> bool {
        self.kind() == 0x80 || (self.kind() == 0x90 && self.d2 == 0)
    }

    pub fn describe(self) -> String {
        let ch = (self.status & 0x0f) + 1;
        match self.kind() {
            0x80 => format!("ch{ch} off {}", self.d1),
            0x90 if self.d2 == 0 => format!("ch{ch} off {}", self.d1),
            0x90 => format!("ch{ch} on {} v{}", self.d1, self.d2),
            0xb0 => format!("ch{ch} cc{}={}", self.d1, self.d2),
            0xe0 => {
                let bend = ((self.d2 as i32) << 7 | self.d1 as i32) - 8192;
                format!("ch{ch} bend {bend}")
            }
            _ => format!("ch{ch} {:02x} {} {}", self.status, self.d1, self.d2),
        }
    }
}

pub struct MidiInput;

impl MidiInput {
    pub fn open() -> bool {
        unsafe { ffi::rt_midi_open() == 0 }
    }

    pub fn close() {
        unsafe { ffi::rt_midi_close() }
    }

    pub fn set_source(name: &str) {
        unsafe { ffi::rt_midi_set_source(name.as_ptr(), name.len()) }
    }

    pub fn sources() -> Vec<String> {
        let n = unsafe { ffi::rt_midi_sources() };
        let mut out = Vec::new();
        for i in 0..n {
            let mut buf = [0u8; 128];
            let used = unsafe { ffi::rt_midi_source_name(i, buf.as_mut_ptr(), buf.len()) };
            if used > 0 {
                out.push(String::from_utf8_lossy(&buf[..used as usize]).into_owned());
            }
        }
        out
    }

    pub fn poll_ui(msgs: &mut [u32], times: &mut [u64]) -> usize {
        unsafe { ffi::rt_midi_poll_ui(msgs.as_mut_ptr(), msgs.len(), times.as_mut_ptr(), times.len()) as usize }
    }

    pub fn poll_audio(msgs: &mut [u32], times: &mut [u64]) -> usize {
        unsafe {
            ffi::rt_midi_poll_audio(msgs.as_mut_ptr(), msgs.len(), times.as_mut_ptr(), times.len()) as usize
        }
    }
}
