use retake_engine::{Kit, Sound, SoundInfo, Trigger};

use crate::how_low::*;

/// The instruments of How Low.
#[derive(Clone, Copy, Debug, Default)]
pub struct Band;

fn info(sound: &str, file: &str, symbol: &str) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: format!("instruments/{file}.rs"),
        symbol: symbol.to_string(),
        mono: false,
    }
}

impl Kit for Band {
    fn sounds(&self) -> Vec<SoundInfo> {
        let mut out = Vec::new();
        for w in ["all", "we", "know", "is", "how", "low", "can", "go"] {
            out.push(info(w, "voice", "lead"));
            for style in [
                "close", "harm", "chop", "stop", "monster", "flow", "reverse", "clear",
            ] {
                out.push(info(&format!("{w}_{style}"), "voice", style));
            }
        }
        for s in [
            "pad",
            "keys",
            "bell",
            "swell",
            "swell_short",
            "swell_fast",
            "swell_even",
            "swell_soft",
            "swell_last",
            "build1",
            "build2",
            "riser",
        ] {
            out.push(info(s, "chords", s));
        }
        for s in [
            "organ",
            "sweep",
            "sweep_slow",
            "sweep_fast",
            "growl",
            "growl2",
            "growl3",
            "yoi",
            "eight",
            "floor",
        ] {
            out.push(info(s, "bass", s));
        }
        for s in [
            "snare",
            "crack",
            "crack_far",
            "snare_soft",
            "roll",
            "rim",
            "clap",
            "tom",
        ] {
            out.push(info(s, "snare", s));
        }
        for s in ["kick", "kick_soft", "kick_far"] {
            out.push(info(s, "kick", s));
        }
        for s in ["hat", "hat_open", "crash"] {
            out.push(info(s, "hats", s));
        }
        out
    }

    fn play(&self, t: Trigger) -> Sound {
        if t.sound == "pad" {
            pad(t)
        } else if t.sound == "keys" {
            keys(t)
        } else if t.sound == "bell" {
            bell(t)
        } else if t.sound == "swell" {
            swell(t)
        } else if t.sound == "swell_short" {
            swell_short(t)
        } else if t.sound == "swell_fast" {
            swell_fast(t)
        } else if t.sound == "swell_even" {
            swell_even(t)
        } else if t.sound == "swell_soft" {
            swell_soft(t)
        } else if t.sound == "swell_last" {
            swell_last(t)
        } else if t.sound == "build1" {
            build1(t)
        } else if t.sound == "build2" {
            build2(t)
        } else if t.sound == "riser" {
            riser(t)
        } else if t.sound == "organ" {
            organ(t)
        } else if t.sound == "sweep" {
            sweep(t)
        } else if t.sound == "sweep_slow" {
            sweep_slow(t)
        } else if t.sound == "sweep_fast" {
            sweep_fast(t)
        } else if t.sound == "growl" {
            growl(t)
        } else if t.sound == "growl2" {
            growl2(t)
        } else if t.sound == "growl3" {
            growl3(t)
        } else if t.sound == "yoi" {
            yoi(t)
        } else if t.sound == "eight" {
            eight(t)
        } else if t.sound == "floor" {
            floor(t)
        } else if t.sound == "snare" {
            snare(t)
        } else if t.sound == "crack" {
            crack(t)
        } else if t.sound == "crack_far" {
            crack_far(t)
        } else if t.sound == "snare_soft" {
            snare_soft(t)
        } else if t.sound == "roll" {
            roll(t)
        } else if t.sound == "rim" {
            rim(t)
        } else if t.sound == "clap" {
            clap(t)
        } else if t.sound == "tom" {
            tom(t)
        } else if t.sound == "kick" {
            kick(t)
        } else if t.sound == "kick_soft" {
            kick_soft(t)
        } else if t.sound == "kick_far" {
            kick_far(t)
        } else if t.sound == "hat" {
            hat(t)
        } else if t.sound == "hat_open" {
            hat_open(t)
        } else if t.sound == "crash" {
            crash(t)
        } else if t.sound.ends_with("_close") {
            close(t)
        } else if t.sound.ends_with("_harm") {
            harm(t)
        } else if t.sound.ends_with("_chop") {
            chop(t)
        } else if t.sound.ends_with("_clear") {
            clear(t)
        } else if t.sound.ends_with("_stop") {
            stop(t)
        } else if t.sound.ends_with("_monster") {
            monster(t)
        } else if t.sound.ends_with("_flow") {
            flow(t)
        } else if t.sound.ends_with("_reverse") {
            reverse(t)
        } else {
            lead(t)
        }
    }
}
