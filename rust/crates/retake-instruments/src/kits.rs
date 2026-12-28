use retake_engine::{Kit, Sound, SoundInfo, Trigger};

fn info(sound: &str, file: &str, symbol: &str, mono: bool) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: format!("instruments/{file}.rs"),
        symbol: symbol.to_string(),
        mono,
    }
}

/// The instruments of tests/how-low.
#[derive(Clone, Copy, Debug, Default)]
pub struct HowLowBand;

impl Kit for HowLowBand {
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
            "sing" => crate::how_low_kit::sing(t),
            "chop" => crate::how_low_kit::chop(t),
            "stab" => crate::how_low_kit::stab(t),
            "pad" => crate::how_low_kit::pad(t),
            "pluck" => crate::how_low_kit::pluck(t),
            "sub" => crate::how_low_kit::sub(t),
            "wob2" => crate::how_low_kit::wob2(t),
            "wob3" => crate::how_low_kit::wob3(t),
            "wob4" => crate::how_low_kit::wob4(t),
            "eight08" => crate::how_low_kit::eight08(t),
            "kick" => crate::how_low_kit::kick(t),
            "snare" => crate::how_low_kit::snare(t),
            "clap" => crate::how_low_kit::clap(t),
            "hat" => crate::how_low_kit::hat(t),
            "openhat" => crate::how_low_kit::openhat(t),
            _ => crate::how_low_kit::rim(t),
        }
    }
}

/// Showcase kit for songs/nodetool-showcase.
#[derive(Clone, Copy, Debug, Default)]
pub struct NodetoolBand;

impl Kit for NodetoolBand {
    fn sounds(&self) -> Vec<SoundInfo> {
        vec![
            info("kick", "sounds", "kick", false),
            info("snare", "sounds", "snare", false),
            info("clap", "sounds", "clap", false),
            info("hat", "sounds", "hat", false),
            info("hat_open", "sounds", "hat_open", false),
            info("tom", "sounds", "tom", false),
            info("crash", "sounds", "crash", false),
            info("moog_bass", "sounds", "moog_bass", true),
            info("moog_growl", "sounds", "moog_growl", true),
            info("epiano", "sounds", "epiano", false),
            info("fm_bell", "sounds", "fm_bell", false),
            info("b3_jazz", "sounds", "b3_jazz", false),
            info("b3_shout", "sounds", "b3_shout", false),
            info("juno_strings", "sounds", "juno_strings", false),
            info("juno_pluck", "sounds", "juno_pluck", false),
            info("prophet_brass", "sounds", "prophet_brass", false),
            info("prophet_sync", "sounds", "prophet_sync", true),
            info("choir_aah", "sounds", "choir_aah", false),
            info("choir_ooh", "sounds", "choir_ooh", false),
            info("strata_horizon", "sounds", "strata_horizon", false),
            info("strata_glass", "sounds", "strata_glass", false),
        ]
    }

    fn play(&self, t: Trigger) -> Sound {
        match t.sound.as_str() {
            "kick" => crate::nodetool::kick(t),
            "snare" => crate::nodetool::snare(t),
            "clap" => crate::nodetool::clap(t),
            "hat" => crate::nodetool::hat(t),
            "hat_open" => crate::nodetool::hat_open(t),
            "tom" => crate::nodetool::tom(t),
            "crash" => crate::nodetool::crash(t),
            "moog_bass" => crate::nodetool::moog_bass(t),
            "moog_growl" => crate::nodetool::moog_growl(t),
            "epiano" => crate::nodetool::epiano(t),
            "fm_bell" => crate::nodetool::fm_bell(t),
            "b3_jazz" => crate::nodetool::b3_jazz(t),
            "b3_shout" => crate::nodetool::b3_shout(t),
            "juno_strings" => crate::nodetool::juno_strings(t),
            "juno_pluck" => crate::nodetool::juno_pluck(t),
            "prophet_brass" => crate::nodetool::prophet_brass(t),
            "prophet_sync" => crate::nodetool::prophet_sync(t),
            "choir_aah" => crate::nodetool::choir_aah(t),
            "choir_ooh" => crate::nodetool::choir_ooh(t),
            "strata_horizon" => crate::nodetool::strata_horizon(t),
            _ => crate::nodetool::strata_glass(t),
        }
    }
}

/// Showcase kit for songs/fablesynth-showcase.
#[derive(Clone, Debug)]
pub struct FableBand {
    bank: crate::fablesynth::Bank,
}

impl Default for FableBand {
    fn default() -> Self {
        Self {
            bank: crate::fablesynth::Bank::new(),
        }
    }
}

impl FableBand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Kit for FableBand {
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
            "kick" => crate::fablesynth_song::kick(t),
            "snare" => crate::fablesynth_song::snare(t),
            "clap" => crate::fablesynth_song::clap(t),
            "hat" => crate::fablesynth_song::hat(t),
            "hat_open" => crate::fablesynth_song::hat_open(t),
            "wt_acid" => crate::fablesynth_song::wt_acid(t, self.bank.clone()),
            "wt_talkbox" => crate::fablesynth_song::wt_talkbox(t, self.bank.clone()),
            "wt_twin_sky" => crate::fablesynth_song::wt_twin_sky(t, self.bank.clone()),
            "wt_velvet" => crate::fablesynth_song::wt_velvet(t, self.bank.clone()),
            "wt_crystal" => crate::fablesynth_song::wt_crystal(t, self.bank.clone()),
            "wt_comb" => crate::fablesynth_song::wt_comb(t, self.bank.clone()),
            "wt_sync" => crate::fablesynth_song::wt_sync(t, self.bank.clone()),
            _ => crate::fablesynth_song::wt_fm_bell(t, self.bank.clone()),
        }
    }
}

pub fn kit_for_folder(folder: &str) -> KitChoice {
    let name = std::path::Path::new(folder)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(folder);
    match name {
        "how-low" => KitChoice::HowLow,
        "nodetool-showcase" => KitChoice::Nodetool,
        "fablesynth-showcase" => KitChoice::Fable,
        _ => KitChoice::HowLow60s,
    }
}

pub enum KitChoice {
    HowLow60s,
    HowLow,
    Nodetool,
    Fable,
}
