use std::collections::HashSet;

use retake_engine::{Kit, Sound, SoundInfo, Trigger};

pub struct WithBuiltins<K: Kit> {
    pub song: K,
    pub grainy_bank: Option<crate::grainy::GrainyBank>,
    pub wt_bank: Option<crate::fablesynth::Bank>,
}

impl<K: Kit> WithBuiltins<K> {
    pub fn with_banks(
        song: K,
        grainy_bank: Option<crate::grainy::GrainyBank>,
        wt_bank: Option<crate::fablesynth::Bank>,
    ) -> Self {
        Self {
            song,
            grainy_bank,
            wt_bank,
        }
    }

    pub fn for_sounds(song: K, sounds: &[String]) -> Self {
        let mut overridden = HashSet::new();
        for info in song.sounds() {
            overridden.insert(info.sound);
        }
        let needed: Vec<String> = sounds
            .iter()
            .filter(|s| !overridden.contains(*s))
            .cloned()
            .collect();
        Self {
            song,
            grainy_bank: grainy_bank_for_sounds(&needed),
            wt_bank: None,
        }
    }
}

pub fn grainy_bank_for_sounds(sounds: &[String]) -> Option<crate::grainy::GrainyBank> {
    let mut sources = Vec::new();
    let mut windows = Vec::new();
    let mut has_horizon = false;
    let mut has_glass = false;
    for s in sounds {
        if s == "rt_strata_horizon" && !has_horizon {
            has_horizon = true;
            let p = crate::grainy::nordic_horizon();
            sources.push(p.source_index);
            windows.push(p.window_type);
        } else if s == "rt_strata_glass" && !has_glass {
            has_glass = true;
            let p = crate::grainy::glass_cathedral();
            sources.push(p.source_index);
            windows.push(p.window_type);
        }
    }
    if sources.is_empty() {
        None
    } else {
        Some(crate::grainy::GrainyBank::for_subset(sources, windows))
    }
}

fn binfo(sound: &str, file: &str, symbol: &str, mono: bool) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: file.to_string(),
        symbol: symbol.to_string(),
        mono,
    }
}

pub fn builtin_sounds() -> Vec<SoundInfo> {
    vec![
        binfo("rt_moog_bass", "instruments/crate::moogx::blood", "play", true),
        binfo("rt_moog_growl", "instruments/crate::moogx::blood", "play", true),
        binfo("rt_moog_lead", "instruments/crate::moogx::blood", "play", true),
        binfo("rt_juno_sub", "instruments/crate::junox::blood", "play", true),
        binfo("rt_juno_strings", "instruments/crate::junox::blood", "play", false),
        binfo("rt_juno_pad", "instruments/crate::junox::blood", "play", false),
        binfo("rt_juno_pluck", "instruments/crate::junox::blood", "play", false),
        binfo("rt_prophet_brass", "instruments/crate::prophetx::blood", "play", false),
        binfo("rt_prophet_sync", "instruments/crate::prophetx::blood", "play", true),
        binfo("rt_epiano", "instruments/crate::dxxx::blood", "play", false),
        binfo("rt_fm_bell", "instruments/crate::dxxx::blood", "play", false),
        binfo("rt_clav", "instruments/crate::dxxx::blood", "play", false),
        binfo("rt_organ_jazz", "instruments/crate::hammondx::blood", "play", false),
        binfo("rt_organ_full", "instruments/crate::hammondx::blood", "play", false),
        binfo("rt_choir_aah", "instruments/crate::choirx::blood", "play", false),
        binfo("rt_choir_ooh", "instruments/crate::choirx::blood", "play", false),
        binfo("rt_strata_horizon", "instruments/crate::grainy::blood", "play", false),
        binfo("rt_strata_glass", "instruments/crate::grainy::blood", "play", false),
        binfo("rt_wt_velvet", "instruments/crate::fablesynth::blood", "play", false),
        binfo("rt_wt_acid", "instruments/crate::fablesynth::blood", "play", true),
        binfo("rt_wt_crystal", "instruments/crate::fablesynth::blood", "play", false),
        binfo("rt_wt_twin_sky", "instruments/crate::fablesynth::blood", "play", false),
        binfo("rt_wt_reese", "instruments/crate::fablesynth::blood", "play", true),
        binfo("rt_wt_lead", "instruments/crate::fablesynth::blood", "play", true),
        binfo("rt_kick", "instruments/crate::drumx::blood", "kick", false),
        binfo("rt_snare", "instruments/crate::drumx::blood", "snare", false),
        binfo("rt_clap", "instruments/crate::drumx::blood", "clap", false),
        binfo("rt_hat", "instruments/crate::drumx::blood", "hat_closed", false),
        binfo("rt_hat_open", "instruments/crate::drumx::blood", "hat_open", false),
        binfo("rt_tom", "instruments/crate::drumx::blood", "tom", false),
        binfo("rt_crash", "instruments/crate::drumx::blood", "crash", false),
    ]
}

pub fn play_builtin_with_banks(
    t: Trigger,
    grainy_bank: Option<&crate::grainy::GrainyBank>,
    wt_bank: Option<&crate::fablesynth::Bank>,
) -> Option<Sound> {
    let s = t.sound.as_str();
    if !s.starts_with("rt_") {
        return None;
    }
    Some(match s {
        "rt_moog_bass" => crate::moogx::play(t, crate::moogx::funky_worm_bass()),
        "rt_moog_growl" => crate::moogx::play(t, crate::moogx::cp3_overload_growl()),
        "rt_moog_lead" => crate::moogx::play(t, crate::moogx::lucky_man_lead()),
        "rt_juno_sub" => crate::junox::play(t, crate::junox::sub_bass()),
        "rt_juno_strings" => crate::junox::play(t, crate::junox::warm_strings()),
        "rt_juno_pad" => crate::junox::play(t, crate::junox::dreamy_pad()),
        "rt_juno_pluck" => crate::junox::play(t, crate::junox::synthwave_pluck()),
        "rt_prophet_brass" => crate::prophetx::play(t, crate::prophetx::prophet_brass_78()),
        "rt_prophet_sync" => crate::prophetx::play(t, crate::prophetx::sync_lead()),
        "rt_epiano" => crate::dxxx::play(t, crate::dxxx::epiano1()),
        "rt_fm_bell" => crate::dxxx::play(t, crate::dxxx::tubular_bells()),
        "rt_clav" => crate::dxxx::play(t, crate::dxxx::clav1()),
        "rt_organ_jazz" => crate::hammondx::play(t, crate::hammondx::jimmy_jazz()),
        "rt_organ_full" => crate::hammondx::play(t, crate::hammondx::full_organ()),
        "rt_choir_aah" => crate::choirx::play(t, crate::choirx::cathedral_satb_aah()),
        "rt_choir_ooh" => crate::choirx::play(t, crate::choirx::nordic_ooh()),
        "rt_strata_horizon" => {
            if let Some(gb) = grainy_bank {
                crate::grainy::play_bank(t, crate::grainy::nordic_horizon(), gb.clone())
            } else {
                crate::grainy::play(t, crate::grainy::nordic_horizon())
            }
        }
        "rt_strata_glass" => {
            if let Some(gb) = grainy_bank {
                crate::grainy::play_bank(t, crate::grainy::glass_cathedral(), gb.clone())
            } else {
                crate::grainy::play(t, crate::grainy::glass_cathedral())
            }
        }
        "rt_wt_velvet" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::velvet_pad(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::velvet_pad())
            }
        }
        "rt_wt_acid" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::acid_line(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::acid_line())
            }
        }
        "rt_wt_crystal" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::crystal_pluck(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::crystal_pluck())
            }
        }
        "rt_wt_twin_sky" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::twin_sky(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::twin_sky())
            }
        }
        "rt_wt_reese" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::reese_bass(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::reese_bass())
            }
        }
        "rt_wt_lead" => {
            if let Some(wb) = wt_bank {
                crate::fablesynth::play_bank(t, crate::fablesynth::sync_lead(), wb.clone())
            } else {
                crate::fablesynth::play(t, crate::fablesynth::sync_lead())
            }
        }
        "rt_kick" => crate::drumx::kick(t, crate::drumx::kick_acoustic()),
        "rt_snare" => crate::drumx::snare(t, crate::drumx::snare_maple()),
        "rt_clap" => crate::drumx::clap(t, crate::drumx::clap_studio()),
        "rt_hat" => crate::drumx::hat_closed(t, crate::drumx::hat_closed_crisp()),
        "rt_hat_open" => crate::drumx::hat_open(t, crate::drumx::hat_open_wash()),
        "rt_tom" => crate::drumx::tom(t, crate::drumx::tom_mid()),
        "rt_crash" => crate::drumx::crash(t, crate::drumx::crash_bronze()),
        _ => return None,
    })
}

pub fn play_builtin(t: Trigger) -> Option<Sound> {
    play_builtin_with_banks(t, None, None)
}

impl<K: Kit> Kit for WithBuiltins<K> {
    fn sounds(&self) -> Vec<SoundInfo> {
        let mut out = self.song.sounds();
        let seen: HashSet<String> = out.iter().map(|s| s.sound.clone()).collect();
        for b in builtin_sounds() {
            if !seen.contains(&b.sound) {
                out.push(b);
            }
        }
        out
    }

    fn play(&self, t: Trigger) -> Sound {
        for s in self.song.sounds() {
            if s.sound == t.sound {
                return self.song.play(t);
            }
        }
        match play_builtin_with_banks(t.clone(), self.grainy_bank.as_ref(), self.wt_bank.as_ref()) {
            Some(sound) => sound,
            None => self.song.play(t),
        }
    }
}
