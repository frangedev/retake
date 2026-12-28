use retake_engine::{Kit, Sound, SoundInfo, Trigger};

fn info(sound: &str, file: &str, symbol: &str, mono: bool) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: format!("instruments/{file}.rs"),
        symbol: symbol.to_string(),
        mono,
    }
}

#[derive(Clone, Debug)]
pub struct Band {
    bank: retake_instruments::fablesynth::Bank,
}

impl Default for Band {
    fn default() -> Self {
        Self { bank: retake_instruments::fablesynth::Bank::new() }
    }
}

impl Band {
    pub fn new() -> Self { Self::default() }
}

impl Kit for Band {
    fn sounds(&self) -> Vec<SoundInfo> {
        vec![
            info("kick", "sounds", "kick", false),
            info("snare", "sounds", "snare", false),
            info("clap", "sounds", "clap", false),
            info("hat", "sounds", "hat", false),
            info("hat_open", "sounds", "hat_open", false),
            info("wt_acid", "sounds", "wt_acid", true),
            info("wt_talkbox", "sounds", "wt_talkbox", true),
            info("wt_twin_sky", "sounds", "wt_twin_sky", false),
            info("wt_velvet", "sounds", "wt_velvet", false),
            info("wt_crystal", "sounds", "wt_crystal", false),
            info("wt_comb", "sounds", "wt_comb", false),
            info("wt_sync", "sounds", "wt_sync", true),
            info("wt_fm_bell", "sounds", "wt_fm_bell", false),
        ]
    }

    fn play(&self, t: Trigger) -> Sound {
        match t.sound.as_str() {
            "kick" => crate::sounds::kick(t),
            "snare" => crate::sounds::snare(t),
            "clap" => crate::sounds::clap(t),
            "hat" => crate::sounds::hat(t),
            "hat_open" => crate::sounds::hat_open(t),
            "wt_acid" => crate::sounds::wt_acid(t, self.bank.clone()),
            "wt_talkbox" => crate::sounds::wt_talkbox(t, self.bank.clone()),
            "wt_twin_sky" => crate::sounds::wt_twin_sky(t, self.bank.clone()),
            "wt_velvet" => crate::sounds::wt_velvet(t, self.bank.clone()),
            "wt_crystal" => crate::sounds::wt_crystal(t, self.bank.clone()),
            "wt_comb" => crate::sounds::wt_comb(t, self.bank.clone()),
            "wt_sync" => crate::sounds::wt_sync(t, self.bank.clone()),
            _ => crate::sounds::wt_fm_bell(t, self.bank.clone()),
        }
    }
}
