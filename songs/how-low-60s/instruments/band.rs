use retake_engine::{Kit, Sound, SoundInfo, Trigger};

fn info(sound: &str, file: &str, symbol: &str) -> SoundInfo {
    SoundInfo {
        sound: sound.to_string(),
        file: format!("instruments/{file}.rs"),
        symbol: symbol.to_string(),
        mono: false,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Band;

impl Kit for Band {
    fn sounds(&self) -> Vec<SoundInfo> {
        let mut out = Vec::new();
        for w in ["all", "we", "know", "is", "how", "low", "can", "go"] {
            out.push(info(w, "voice", "lead"));
            for style in ["close", "harm", "chop", "stop", "monster", "flow", "reverse", "clear"] {
                out.push(info(&format!("{w}_{style}"), "voice", style));
            }
        }
        for s in ["pad", "keys", "bell", "swell", "swell_short", "swell_fast", "swell_even", "swell_soft", "swell_last", "build1", "build2", "riser"] {
            out.push(info(s, "chords", s));
        }
        for s in ["organ", "sweep", "sweep_slow", "sweep_fast", "growl", "growl2", "growl3", "yoi", "eight", "floor"] {
            out.push(info(s, "bass", s));
        }
        for s in ["snare", "crack", "crack_far", "snare_soft", "roll", "rim", "clap", "tom"] {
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
        if t.sound == "pad" { crate::chords::pad(t) }
        else if t.sound == "keys" { crate::chords::keys(t) }
        else if t.sound == "bell" { crate::chords::bell(t) }
        else if t.sound == "swell" { crate::chords::swell(t) }
        else if t.sound == "swell_short" { crate::chords::swell_short(t) }
        else if t.sound == "swell_fast" { crate::chords::swell_fast(t) }
        else if t.sound == "swell_even" { crate::chords::swell_even(t) }
        else if t.sound == "swell_soft" { crate::chords::swell_soft(t) }
        else if t.sound == "swell_last" { crate::chords::swell_last(t) }
        else if t.sound == "build1" { crate::chords::build1(t) }
        else if t.sound == "build2" { crate::chords::build2(t) }
        else if t.sound == "riser" { crate::chords::riser(t) }
        else if t.sound == "organ" { crate::bass::organ(t) }
        else if t.sound == "sweep" { crate::bass::sweep(t) }
        else if t.sound == "sweep_slow" { crate::bass::sweep_slow(t) }
        else if t.sound == "sweep_fast" { crate::bass::sweep_fast(t) }
        else if t.sound == "growl" { crate::bass::growl(t) }
        else if t.sound == "growl2" { crate::bass::growl2(t) }
        else if t.sound == "growl3" { crate::bass::growl3(t) }
        else if t.sound == "yoi" { crate::bass::yoi(t) }
        else if t.sound == "eight" { crate::bass::eight(t) }
        else if t.sound == "floor" { crate::bass::floor(t) }
        else if t.sound == "snare" { crate::snare::snare(t) }
        else if t.sound == "crack" { crate::snare::crack(t) }
        else if t.sound == "crack_far" { crate::snare::crack_far(t) }
        else if t.sound == "snare_soft" { crate::snare::snare_soft(t) }
        else if t.sound == "roll" { crate::snare::roll(t) }
        else if t.sound == "rim" { crate::snare::rim(t) }
        else if t.sound == "clap" { crate::snare::clap(t) }
        else if t.sound == "tom" { crate::snare::tom(t) }
        else if t.sound == "kick" { crate::kick::kick(t) }
        else if t.sound == "kick_soft" { crate::kick::kick_soft(t) }
        else if t.sound == "kick_far" { crate::kick::kick_far(t) }
        else if t.sound == "hat" { crate::hats::hat(t) }
        else if t.sound == "hat_open" { crate::hats::hat_open(t) }
        else if t.sound == "crash" { crate::hats::crash(t) }
        else if t.sound.ends_with("_close") { crate::voice::close(t) }
        else if t.sound.ends_with("_harm") { crate::voice::harm(t) }
        else if t.sound.ends_with("_chop") { crate::voice::chop(t) }
        else if t.sound.ends_with("_clear") { crate::voice::clear(t) }
        else if t.sound.ends_with("_stop") { crate::voice::stop(t) }
        else if t.sound.ends_with("_monster") { crate::voice::monster(t) }
        else if t.sound.ends_with("_flow") { crate::voice::flow(t) }
        else if t.sound.ends_with("_reverse") { crate::voice::reverse(t) }
        else { crate::voice::lead(t) }
    }
}
