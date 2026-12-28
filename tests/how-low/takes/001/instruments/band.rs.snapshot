use retake_engine::{Kit, Sound, SoundInfo, Trigger};

fn info(sound: &str, file: &str, symbol: &str, mono: bool) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: format!("instruments/{file}.rs"),
        symbol: symbol.to_string(),
        mono,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Band;

impl Kit for Band {
    fn sounds(&self) -> Vec<SoundInfo> {
        vec![
            info("sing", "sounds", "sing", true),
            info("chop", "sounds", "chop", true),
            info("stab", "sounds", "stab", false),
            info("pad", "sounds", "pad", false),
            info("pluck", "sounds", "pluck", false),
            info("sub", "sounds", "sub", true),
            info("wob2", "sounds", "wob2", true),
            info("wob3", "sounds", "wob3", true),
            info("wob4", "sounds", "wob4", true),
            info("eight08", "sounds", "eight08", true),
            info("kick", "sounds", "kick", true),
            info("snare", "sounds", "snare", false),
            info("clap", "sounds", "clap", false),
            info("hat", "sounds", "hat", false),
            info("openhat", "sounds", "openhat", false),
            info("rim", "sounds", "rim", false),
        ]
    }

    fn play(&self, t: Trigger) -> Sound {
        match t.sound.as_str() {
            "sing" => crate::sounds::sing(t),
            "chop" => crate::sounds::chop(t),
            "stab" => crate::sounds::stab(t),
            "pad" => crate::sounds::pad(t),
            "pluck" => crate::sounds::pluck(t),
            "sub" => crate::sounds::sub(t),
            "wob2" => crate::sounds::wob2(t),
            "wob3" => crate::sounds::wob3(t),
            "wob4" => crate::sounds::wob4(t),
            "eight08" => crate::sounds::eight08(t),
            "kick" => crate::sounds::kick(t),
            "snare" => crate::sounds::snare(t),
            "clap" => crate::sounds::clap(t),
            "hat" => crate::sounds::hat(t),
            "openhat" => crate::sounds::openhat(t),
            _ => crate::sounds::rim(t),
        }
    }
}
