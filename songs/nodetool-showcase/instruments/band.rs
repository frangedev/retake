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
            "kick" => crate::sounds::kick(t),
            "snare" => crate::sounds::snare(t),
            "clap" => crate::sounds::clap(t),
            "hat" => crate::sounds::hat(t),
            "hat_open" => crate::sounds::hat_open(t),
            "tom" => crate::sounds::tom(t),
            "crash" => crate::sounds::crash(t),
            "moog_bass" => crate::sounds::moog_bass(t),
            "moog_growl" => crate::sounds::moog_growl(t),
            "epiano" => crate::sounds::epiano(t),
            "fm_bell" => crate::sounds::fm_bell(t),
            "b3_jazz" => crate::sounds::b3_jazz(t),
            "b3_shout" => crate::sounds::b3_shout(t),
            "juno_strings" => crate::sounds::juno_strings(t),
            "juno_pluck" => crate::sounds::juno_pluck(t),
            "prophet_brass" => crate::sounds::prophet_brass(t),
            "prophet_sync" => crate::sounds::prophet_sync(t),
            "choir_aah" => crate::sounds::choir_aah(t),
            "choir_ooh" => crate::sounds::choir_ooh(t),
            "strata_horizon" => crate::sounds::strata_horizon(t),
            _ => crate::sounds::strata_glass(t),
        }
    }
}
