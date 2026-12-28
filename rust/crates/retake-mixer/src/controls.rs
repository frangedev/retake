//! The permanent controls of Retake: one data-driven table that the UI builds itself from.

pub const SAMPLE_RATE: u64 = 48000;
pub const MAX_LANES: u64 = 16;
/// Stored value of a dB control that is "Off". JSON has no -infinity.
pub const OFF_DB: f32 = -120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Mute,
    Solo,
    Level,
    Pan,
    Tone,
    Drive,
    Space,
    Echo,
    LowCut,
    Punch,
    Pump,
    CompOn,
    Threshold,
    Ratio,
    Attack,
    Release,
    Key,
    KeyHP,
    OttOn,
    Depth,
    OttTime,
    Up,
    Down,
    EqOn,
    Band1Gain,
    Band1Hz,
    Band1Q,
    Band1Shape,
    Band2Gain,
    Band2Hz,
    Band2Q,
    Band2Shape,
    Band3Gain,
    Band3Hz,
    Band3Q,
    Band3Shape,
    Band4Gain,
    Band4Hz,
    Band4Q,
    Band4Shape,
    MasterLevel,
    Ceiling,
    MasterPump,
    Reverb,
    EchoTime,
    Repeats,
    MasterCompOn,
    MasterThreshold,
    MasterRatio,
    MasterAttack,
    MasterRelease,
    MasterKey,
    MasterKeyHP,
    MasterOttOn,
    MasterDepth,
    MasterOttTime,
    MasterUp,
    MasterDown,
    MasterEqOn,
    MasterBand1Gain,
    MasterBand1Hz,
    MasterBand1Q,
    MasterBand1Shape,
    MasterBand2Gain,
    MasterBand2Hz,
    MasterBand2Q,
    MasterBand2Shape,
    MasterBand3Gain,
    MasterBand3Hz,
    MasterBand3Q,
    MasterBand3Shape,
    MasterBand4Gain,
    MasterBand4Hz,
    MasterBand4Q,
    MasterBand4Shape,
    Plate,
    Damp,
    FinishOn,
    Rumble,
    MonoBass,
    Width,
    BalanceTilt,
    Push,
    SoftClip,
    Trim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Lane,
    Master,
}

/// How a control shows, and how its slider position maps to its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    Db,
    Pan,
    TiltDb,
    Percent,
    SignedPercent,
    Hertz,
    Seconds,
    NoteTime,
    Millis,
    Ratio,
    Factor,
    Scalar,
    Source,
    Shape,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub control: Control,
    /// Key in `mixer.json`; unique within its scope.
    pub key: String,
    pub title: String,
    pub scope: Scope,
    pub kind: Kind,
    pub min: f32,
    pub max: f32,
    /// Stored value that means "Off", for controls that have an off state.
    pub off: Option<f32>,
    pub default: f32,
    pub step: f32,
    pub fine_step: f32,
    /// true: in the lane row or master panel. false: one click away.
    pub always: bool,
}

pub const CONTROL_COUNT: u64 = 85;
pub const LANE_CONTROL_COUNT: u64 = 40;

const ALL_CONTROLS: [Control; 85] = [
    Control::Mute,
    Control::Solo,
    Control::Level,
    Control::Pan,
    Control::Tone,
    Control::Drive,
    Control::Space,
    Control::Echo,
    Control::LowCut,
    Control::Punch,
    Control::Pump,
    Control::CompOn,
    Control::Threshold,
    Control::Ratio,
    Control::Attack,
    Control::Release,
    Control::Key,
    Control::KeyHP,
    Control::OttOn,
    Control::Depth,
    Control::OttTime,
    Control::Up,
    Control::Down,
    Control::EqOn,
    Control::Band1Gain,
    Control::Band1Hz,
    Control::Band1Q,
    Control::Band1Shape,
    Control::Band2Gain,
    Control::Band2Hz,
    Control::Band2Q,
    Control::Band2Shape,
    Control::Band3Gain,
    Control::Band3Hz,
    Control::Band3Q,
    Control::Band3Shape,
    Control::Band4Gain,
    Control::Band4Hz,
    Control::Band4Q,
    Control::Band4Shape,
    Control::MasterLevel,
    Control::Ceiling,
    Control::MasterPump,
    Control::Reverb,
    Control::EchoTime,
    Control::Repeats,
    Control::MasterCompOn,
    Control::MasterThreshold,
    Control::MasterRatio,
    Control::MasterAttack,
    Control::MasterRelease,
    Control::MasterKey,
    Control::MasterKeyHP,
    Control::MasterOttOn,
    Control::MasterDepth,
    Control::MasterOttTime,
    Control::MasterUp,
    Control::MasterDown,
    Control::MasterEqOn,
    Control::MasterBand1Gain,
    Control::MasterBand1Hz,
    Control::MasterBand1Q,
    Control::MasterBand1Shape,
    Control::MasterBand2Gain,
    Control::MasterBand2Hz,
    Control::MasterBand2Q,
    Control::MasterBand2Shape,
    Control::MasterBand3Gain,
    Control::MasterBand3Hz,
    Control::MasterBand3Q,
    Control::MasterBand3Shape,
    Control::MasterBand4Gain,
    Control::MasterBand4Hz,
    Control::MasterBand4Q,
    Control::MasterBand4Shape,
    Control::Plate,
    Control::Damp,
    Control::FinishOn,
    Control::Rumble,
    Control::MonoBass,
    Control::Width,
    Control::BalanceTilt,
    Control::Push,
    Control::SoftClip,
    Control::Trim,
];

pub fn control_at(i: u64) -> Control {
    ALL_CONTROLS[i as usize]
}

impl Control {
    pub fn index(self) -> u64 {
        match self {
            Control::Mute => 0,
            Control::Solo => 1,
            Control::Level => 2,
            Control::Pan => 3,
            Control::Tone => 4,
            Control::Drive => 5,
            Control::Space => 6,
            Control::Echo => 7,
            Control::LowCut => 8,
            Control::Punch => 9,
            Control::Pump => 10,
            Control::CompOn => 11,
            Control::Threshold => 12,
            Control::Ratio => 13,
            Control::Attack => 14,
            Control::Release => 15,
            Control::Key => 16,
            Control::KeyHP => 17,
            Control::OttOn => 18,
            Control::Depth => 19,
            Control::OttTime => 20,
            Control::Up => 21,
            Control::Down => 22,
            Control::EqOn => 23,
            Control::Band1Gain => 24,
            Control::Band1Hz => 25,
            Control::Band1Q => 26,
            Control::Band1Shape => 27,
            Control::Band2Gain => 28,
            Control::Band2Hz => 29,
            Control::Band2Q => 30,
            Control::Band2Shape => 31,
            Control::Band3Gain => 32,
            Control::Band3Hz => 33,
            Control::Band3Q => 34,
            Control::Band3Shape => 35,
            Control::Band4Gain => 36,
            Control::Band4Hz => 37,
            Control::Band4Q => 38,
            Control::Band4Shape => 39,
            Control::MasterLevel => 40,
            Control::Ceiling => 41,
            Control::MasterPump => 42,
            Control::Reverb => 43,
            Control::EchoTime => 44,
            Control::Repeats => 45,
            Control::MasterCompOn => 46,
            Control::MasterThreshold => 47,
            Control::MasterRatio => 48,
            Control::MasterAttack => 49,
            Control::MasterRelease => 50,
            Control::MasterKey => 51,
            Control::MasterKeyHP => 52,
            Control::MasterOttOn => 53,
            Control::MasterDepth => 54,
            Control::MasterOttTime => 55,
            Control::MasterUp => 56,
            Control::MasterDown => 57,
            Control::MasterEqOn => 58,
            Control::MasterBand1Gain => 59,
            Control::MasterBand1Hz => 60,
            Control::MasterBand1Q => 61,
            Control::MasterBand1Shape => 62,
            Control::MasterBand2Gain => 63,
            Control::MasterBand2Hz => 64,
            Control::MasterBand2Q => 65,
            Control::MasterBand2Shape => 66,
            Control::MasterBand3Gain => 67,
            Control::MasterBand3Hz => 68,
            Control::MasterBand3Q => 69,
            Control::MasterBand3Shape => 70,
            Control::MasterBand4Gain => 71,
            Control::MasterBand4Hz => 72,
            Control::MasterBand4Q => 73,
            Control::MasterBand4Shape => 74,
            Control::Plate => 75,
            Control::Damp => 76,
            Control::FinishOn => 77,
            Control::Rumble => 78,
            Control::MonoBass => 79,
            Control::Width => 80,
            Control::BalanceTilt => 81,
            Control::Push => 82,
            Control::SoftClip => 83,
            Control::Trim => 84,
        }
    }

    /// The table. Ranges, off states, defaults and steps live here and nowhere else.
    pub fn spec(self) -> Spec {
        let scope = if self.index() < LANE_CONTROL_COUNT {
            Scope::Lane
        } else {
            Scope::Master
        };
        match self {
            Control::CompOn | Control::MasterCompOn => {
                row(self, "comp_on", "Comp", scope, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::Threshold | Control::MasterThreshold => {
                row(self, "threshold", "Threshold", scope, Kind::Db, -40.0, 0.0, None, -16.0, 1.0, 0.1, false)
            }
            Control::Ratio | Control::MasterRatio => {
                row(self, "ratio", "Ratio", scope, Kind::Ratio, 1.0, 20.0, None, 4.0, 0.5, 0.1, false)
            }
            Control::Attack | Control::MasterAttack => {
                row(self, "attack_ms", "Attack", scope, Kind::Millis, 0.1, 100.0, None, 3.0, 1.0, 0.1, false)
            }
            Control::Release | Control::MasterRelease => {
                row(self, "release_ms", "Release", scope, Kind::Millis, 10.0, 2000.0, None, 250.0, 10.0, 1.0, false)
            }
            Control::Key | Control::MasterKey => {
                row(self, "key_lane", "Key", scope, Kind::Source, 0.0, 16.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::KeyHP | Control::MasterKeyHP => {
                row(self, "key_hp", "Key HP", scope, Kind::Hertz, 20.0, 500.0, None, 20.0, 10.0, 1.0, false)
            }
            Control::OttOn | Control::MasterOttOn => {
                row(self, "ott_on", "OTT", scope, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::Depth | Control::MasterDepth => {
                row(self, "ott_depth", "Depth", scope, Kind::Percent, 0.0, 100.0, None, 35.0, 5.0, 1.0, false)
            }
            Control::OttTime | Control::MasterOttTime => {
                row(self, "ott_time", "Time", scope, Kind::Factor, 0.01, 10.0, None, 1.0, 0.1, 0.01, false)
            }
            Control::Up | Control::MasterUp => {
                row(self, "ott_up", "Up", scope, Kind::Percent, 0.0, 200.0, None, 100.0, 5.0, 1.0, false)
            }
            Control::Down | Control::MasterDown => {
                row(self, "ott_down", "Down", scope, Kind::Percent, 0.0, 200.0, None, 100.0, 5.0, 1.0, false)
            }
            Control::EqOn | Control::MasterEqOn => {
                row(self, "eq_on", "EQ", scope, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::Band1Gain | Control::MasterBand1Gain => {
                row(self, "eq1_gain", "1 Gain", scope, Kind::TiltDb, -15.0, 15.0, None, 0.0, 1.0, 0.1, false)
            }
            Control::Band1Hz | Control::MasterBand1Hz => {
                row(self, "eq1_hz", "1 Freq", scope, Kind::Hertz, 20.0, 20000.0, None, 120.0, 20.0, 1.0, false)
            }
            Control::Band1Q | Control::MasterBand1Q => {
                row(self, "eq1_q", "1 Q", scope, Kind::Scalar, 0.2, 12.0, None, 0.71, 0.1, 0.01, false)
            }
            Control::Band1Shape | Control::MasterBand1Shape => {
                row(self, "eq1_shape", "1 Type", scope, Kind::Shape, 0.0, 2.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::Band2Gain | Control::MasterBand2Gain => {
                row(self, "eq2_gain", "2 Gain", scope, Kind::TiltDb, -15.0, 15.0, None, 0.0, 1.0, 0.1, false)
            }
            Control::Band2Hz | Control::MasterBand2Hz => {
                row(self, "eq2_hz", "2 Freq", scope, Kind::Hertz, 20.0, 20000.0, None, 900.0, 20.0, 1.0, false)
            }
            Control::Band2Q | Control::MasterBand2Q => {
                row(self, "eq2_q", "2 Q", scope, Kind::Scalar, 0.2, 12.0, None, 0.9, 0.1, 0.01, false)
            }
            Control::Band2Shape | Control::MasterBand2Shape => {
                row(self, "eq2_shape", "2 Type", scope, Kind::Shape, 0.0, 2.0, None, 1.0, 1.0, 1.0, false)
            }
            Control::Band3Gain | Control::MasterBand3Gain => {
                row(self, "eq3_gain", "3 Gain", scope, Kind::TiltDb, -15.0, 15.0, None, 0.0, 1.0, 0.1, false)
            }
            Control::Band3Hz | Control::MasterBand3Hz => {
                row(self, "eq3_hz", "3 Freq", scope, Kind::Hertz, 20.0, 20000.0, None, 2500.0, 20.0, 1.0, false)
            }
            Control::Band3Q | Control::MasterBand3Q => {
                row(self, "eq3_q", "3 Q", scope, Kind::Scalar, 0.2, 12.0, None, 0.9, 0.1, 0.01, false)
            }
            Control::Band3Shape | Control::MasterBand3Shape => {
                row(self, "eq3_shape", "3 Type", scope, Kind::Shape, 0.0, 2.0, None, 1.0, 1.0, 1.0, false)
            }
            Control::Band4Gain | Control::MasterBand4Gain => {
                row(self, "eq4_gain", "4 Gain", scope, Kind::TiltDb, -15.0, 15.0, None, 0.0, 1.0, 0.1, false)
            }
            Control::Band4Hz | Control::MasterBand4Hz => {
                row(self, "eq4_hz", "4 Freq", scope, Kind::Hertz, 20.0, 20000.0, None, 6000.0, 20.0, 1.0, false)
            }
            Control::Band4Q | Control::MasterBand4Q => {
                row(self, "eq4_q", "4 Q", scope, Kind::Scalar, 0.2, 12.0, None, 0.71, 0.1, 0.01, false)
            }
            Control::Band4Shape | Control::MasterBand4Shape => {
                row(self, "eq4_shape", "4 Type", scope, Kind::Shape, 0.0, 2.0, None, 2.0, 1.0, 1.0, false)
            }
            Control::Plate => row(self, "plate", "Plate", Scope::Master, Kind::Percent, 0.0, 100.0, None, 0.0, 5.0, 1.0, false),
            Control::FinishOn => {
                row(self, "mastering", "Finish", Scope::Master, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, false)
            }
            Control::Rumble => {
                row(self, "rumble", "Low cut", Scope::Master, Kind::Hertz, 15.0, 80.0, Some(0.0), 0.0, 5.0, 1.0, false)
            }
            Control::MonoBass => {
                row(self, "mono_bass", "Mono bass", Scope::Master, Kind::Hertz, 30.0, 350.0, Some(0.0), 0.0, 10.0, 1.0, false)
            }
            Control::Width => row(self, "width", "Width", Scope::Master, Kind::Percent, 0.0, 180.0, None, 100.0, 5.0, 1.0, false),
            Control::BalanceTilt => {
                row(self, "tilt", "Tilt", Scope::Master, Kind::TiltDb, -4.0, 4.0, None, 0.0, 0.5, 0.1, false)
            }
            Control::Push => row(self, "push", "Push", Scope::Master, Kind::TiltDb, 0.0, 12.0, None, 0.0, 0.5, 0.1, false),
            Control::SoftClip => {
                row(self, "soft_clip", "Soft clip", Scope::Master, Kind::Percent, 0.0, 100.0, None, 0.0, 5.0, 1.0, false)
            }
            Control::Trim => row(self, "trim", "Trim", Scope::Master, Kind::TiltDb, -12.0, 6.0, None, 0.0, 0.5, 0.1, false),
            Control::Damp => {
                row(self, "plate_damp", "Damp", Scope::Master, Kind::Percent, 0.0, 100.0, None, 50.0, 5.0, 1.0, false)
            }
            Control::Mute => row(self, "mute", "Mute", Scope::Lane, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, true),
            Control::Solo => row(self, "solo", "Solo", Scope::Lane, Kind::Toggle, 0.0, 1.0, None, 0.0, 1.0, 1.0, true),
            Control::Level => {
                row(self, "level", "Level", Scope::Lane, Kind::Db, -48.0, 12.0, Some(OFF_DB), 0.0, 1.0, 0.1, true)
            }
            Control::Pan => row(self, "pan", "Pan", Scope::Lane, Kind::Pan, -100.0, 100.0, None, 0.0, 5.0, 1.0, true),
            Control::Tone => row(self, "tone", "Tone", Scope::Lane, Kind::TiltDb, -6.0, 6.0, None, 0.0, 0.5, 0.1, true),
            Control::Drive => row(self, "drive", "Drive", Scope::Lane, Kind::Percent, 0.0, 100.0, None, 0.0, 5.0, 1.0, true),
            Control::Space => {
                row(self, "space", "Space", Scope::Lane, Kind::Db, -48.0, 0.0, Some(OFF_DB), OFF_DB, 1.0, 0.1, true)
            }
            Control::Echo => {
                row(self, "echo", "Echo", Scope::Lane, Kind::Db, -48.0, 0.0, Some(OFF_DB), OFF_DB, 1.0, 0.1, false)
            }
            Control::LowCut => {
                row(self, "low_cut", "Low cut", Scope::Lane, Kind::Hertz, 20.0, 400.0, Some(0.0), 0.0, 10.0, 1.0, false)
            }
            Control::Punch => {
                row(self, "punch", "Punch", Scope::Lane, Kind::SignedPercent, -100.0, 100.0, None, 0.0, 5.0, 1.0, false)
            }
            Control::Pump => row(self, "pump", "Pump", Scope::Lane, Kind::Percent, 0.0, 100.0, None, 0.0, 5.0, 1.0, false),
            Control::MasterLevel => {
                row(self, "level", "Level", Scope::Master, Kind::Db, -48.0, 6.0, Some(OFF_DB), 0.0, 1.0, 0.1, true)
            }
            Control::Ceiling => row(self, "ceiling", "Ceiling", Scope::Master, Kind::Db, -6.0, -1.0, None, -1.0, 0.5, 0.1, true),
            Control::MasterPump => {
                row(self, "pump", "Pump", Scope::Master, Kind::Percent, 0.0, 100.0, None, 100.0, 5.0, 1.0, true)
            }
            Control::Reverb => row(self, "reverb", "Reverb", Scope::Master, Kind::Seconds, 0.3, 6.0, None, 1.8, 0.1, 0.01, true),
            Control::EchoTime => {
                row(self, "echo", "Echo", Scope::Master, Kind::NoteTime, 0.03125, 0.5, None, 0.125, 1.0, 1.0, true)
            }
            Control::Repeats => {
                row(self, "repeats", "Repeats", Scope::Master, Kind::Percent, 0.0, 85.0, None, 35.0, 5.0, 1.0, true)
            }
        }
    }
}

fn row(
    control: Control,
    key: &str,
    title: &str,
    scope: Scope,
    kind: Kind,
    min: f32,
    max: f32,
    off: Option<f32>,
    default: f32,
    step: f32,
    fine_step: f32,
    always: bool,
) -> Spec {
    Spec {
        control,
        key: key.to_string(),
        title: title.to_string(),
        scope,
        kind,
        min,
        max,
        off,
        default,
        step,
        fine_step,
        always,
    }
}

/// All controls in screen order.
pub fn controls() -> Vec<Spec> {
    let mut out = Vec::with_capacity(CONTROL_COUNT as usize);
    for i in 0..CONTROL_COUNT {
        out.push(control_at(i).spec());
    }
    out
}

fn find_insert_control(key: &str) -> Option<Control> {
    if key.is_empty() {
        return None;
    }
    let b = key.as_bytes();
    match b[0] {
        b'a' => {
            if key == "attack_ms" {
                Some(Control::Attack)
            } else {
                None
            }
        }
        b'c' => {
            if key == "comp_on" {
                Some(Control::CompOn)
            } else {
                None
            }
        }
        b'e' => {
            if key == "eq_on" {
                return Some(Control::EqOn);
            }
            if key.len() < 5 || b[1] != b'q' {
                return None;
            }
            match b[2] {
                b'1' => {
                    if key == "eq1_gain" {
                        Some(Control::Band1Gain)
                    } else if key == "eq1_hz" {
                        Some(Control::Band1Hz)
                    } else if key == "eq1_q" {
                        Some(Control::Band1Q)
                    } else if key == "eq1_shape" {
                        Some(Control::Band1Shape)
                    } else {
                        None
                    }
                }
                b'2' => {
                    if key == "eq2_gain" {
                        Some(Control::Band2Gain)
                    } else if key == "eq2_hz" {
                        Some(Control::Band2Hz)
                    } else if key == "eq2_q" {
                        Some(Control::Band2Q)
                    } else if key == "eq2_shape" {
                        Some(Control::Band2Shape)
                    } else {
                        None
                    }
                }
                b'3' => {
                    if key == "eq3_gain" {
                        Some(Control::Band3Gain)
                    } else if key == "eq3_hz" {
                        Some(Control::Band3Hz)
                    } else if key == "eq3_q" {
                        Some(Control::Band3Q)
                    } else if key == "eq3_shape" {
                        Some(Control::Band3Shape)
                    } else {
                        None
                    }
                }
                b'4' => {
                    if key == "eq4_gain" {
                        Some(Control::Band4Gain)
                    } else if key == "eq4_hz" {
                        Some(Control::Band4Hz)
                    } else if key == "eq4_q" {
                        Some(Control::Band4Q)
                    } else if key == "eq4_shape" {
                        Some(Control::Band4Shape)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        b'k' => {
            if key == "key_lane" {
                Some(Control::Key)
            } else if key == "key_hp" {
                Some(Control::KeyHP)
            } else {
                None
            }
        }
        b'o' => {
            if key == "ott_on" {
                Some(Control::OttOn)
            } else if key == "ott_depth" {
                Some(Control::Depth)
            } else if key == "ott_time" {
                Some(Control::OttTime)
            } else if key == "ott_up" {
                Some(Control::Up)
            } else if key == "ott_down" {
                Some(Control::Down)
            } else {
                None
            }
        }
        b'r' => {
            if key == "ratio" {
                Some(Control::Ratio)
            } else if key == "release_ms" {
                Some(Control::Release)
            } else {
                None
            }
        }
        b't' => {
            if key == "threshold" {
                Some(Control::Threshold)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn find_control(scope: Scope, key: &str) -> Option<Control> {
    if key.is_empty() {
        return None;
    }
    let b0 = key.as_bytes()[0];
    match scope {
        Scope::Lane => {
            match b0 {
                b'd' if key == "drive" => return Some(Control::Drive),
                b'e' if key == "echo" => return Some(Control::Echo),
                b'l' if key == "level" => return Some(Control::Level),
                b'l' if key == "low_cut" => return Some(Control::LowCut),
                b'm' if key == "mute" => return Some(Control::Mute),
                b'p' if key == "pan" => return Some(Control::Pan),
                b'p' if key == "punch" => return Some(Control::Punch),
                b'p' if key == "pump" => return Some(Control::Pump),
                b's' if key == "solo" => return Some(Control::Solo),
                b's' if key == "space" => return Some(Control::Space),
                b't' if key == "tone" => return Some(Control::Tone),
                _ => {}
            }
            find_insert_control(key)
        }
        Scope::Master => {
            match b0 {
                b'c' if key == "ceiling" => return Some(Control::Ceiling),
                b'e' if key == "echo" => return Some(Control::EchoTime),
                b'l' if key == "level" => return Some(Control::MasterLevel),
                b'm' if key == "mastering" => return Some(Control::FinishOn),
                b'm' if key == "mono_bass" => return Some(Control::MonoBass),
                b'p' if key == "pump" => return Some(Control::MasterPump),
                b'p' if key == "plate" => return Some(Control::Plate),
                b'p' if key == "plate_damp" => return Some(Control::Damp),
                b'p' if key == "push" => return Some(Control::Push),
                b'r' if key == "reverb" => return Some(Control::Reverb),
                b'r' if key == "repeats" => return Some(Control::Repeats),
                b'r' if key == "rumble" => return Some(Control::Rumble),
                b's' if key == "soft_clip" => return Some(Control::SoftClip),
                b't' if key == "tilt" => return Some(Control::BalanceTilt),
                b't' if key == "trim" => return Some(Control::Trim),
                b'w' if key == "width" => return Some(Control::Width),
                _ => {}
            }
            find_insert_control(key).map(|c| insert_control(true, c))
        }
    }
}

/// Echo times as fractions of a whole note: 1/32 to 1/2.
pub const NOTE_COUNT: u64 = 7;

const NOTES: [f32; 7] = [0.03125, 0.0625, 0.125, 0.1875, 0.25, 0.375, 0.5];
const NOTE_NAMES: [&str; 7] = ["1/32", "1/16", "1/8", "3/16", "1/4", "3/8", "1/2"];

pub fn note_at(i: u64) -> f32 {
    NOTES[i as usize]
}

fn note_label(i: u64) -> &'static str {
    NOTE_NAMES[i as usize]
}

fn nearest_note(v: f32) -> u64 {
    let mut best = 0u64;
    for i in 1..NOTE_COUNT {
        if (note_at(i) - v).abs() < (note_at(best) - v).abs() {
            best = i;
        }
    }
    best
}

impl Spec {
    pub fn is_off(&self, v: f32) -> bool {
        if let Some(o) = self.off {
            v < self.min && o < self.min
        } else {
            false
        }
    }

    /// Puts a value in range. Non-finite input gives the default.
    pub fn clamp(&self, v: f32) -> f32 {
        if !v.is_finite() {
            return self.default;
        }
        if let Some(o) = self.off {
            if v < self.min {
                return o;
            }
        }
        match self.kind {
            Kind::Source | Kind::Shape => v.clamp(self.min, self.max).round(),
            Kind::Toggle => {
                if v >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Kind::NoteTime => note_at(nearest_note(v)),
            _ => v.clamp(self.min, self.max),
        }
    }

    /// Value -> slider position 0..1.
    pub fn to_position(&self, value: f32) -> f32 {
        let v = self.clamp(value);
        if self.kind == Kind::NoteTime {
            return nearest_note(v) as f32 / (NOTE_COUNT - 1) as f32;
        }
        if self.is_off(v) {
            return 0.0;
        }
        let t = if self.kind == Kind::Hertz || self.kind == Kind::Millis || self.kind == Kind::Factor {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        };
        if self.off.is_some() {
            OFF_ZONE + t * (1.0 - OFF_ZONE)
        } else {
            t
        }
    }

    /// Slider position 0..1 -> value, snapped to the fine step.
    pub fn from_position(&self, position: f32) -> f32 {
        let p = position.clamp(0.0, 1.0);
        if self.kind == Kind::NoteTime {
            return note_at((p * (NOTE_COUNT - 1) as f32).round() as u64);
        }
        let mut t = p;
        if let Some(o) = self.off {
            if p < OFF_ZONE * 0.5 {
                return o;
            }
            t = ((p - OFF_ZONE) / (1.0 - OFF_ZONE)).clamp(0.0, 1.0);
        }
        let raw = if self.kind == Kind::Hertz || self.kind == Kind::Millis || self.kind == Kind::Factor {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + t * (self.max - self.min)
        };
        if self.kind == Kind::Toggle {
            return self.clamp(raw);
        }
        // Divide by steps-per-unit so that -8.0 is exactly -8.0.
        let per = (1.0 / self.fine_step).round();
        ((raw * per).round() / per).clamp(self.min, self.max)
    }

    /// One keyboard step up (dir = 1) or down (dir = -1).
    pub fn nudge(&self, value: f32, dir: f32, fine: bool) -> f32 {
        let v = self.clamp(value);
        if self.kind == Kind::NoteTime {
            let i = nearest_note(v);
            return note_at(if dir > 0.0 {
                (i + 1).min(NOTE_COUNT - 1)
            } else if i == 0 {
                0
            } else {
                i - 1
            });
        }
        if self.is_off(v) {
            return if dir > 0.0 { self.min } else { v };
        }
        let next = v + dir * (if fine { self.fine_step } else { self.step });
        if let Some(o) = self.off {
            if next < self.min - 0.001 {
                return o;
            }
        }
        self.clamp((next * 1000.0).round() / 1000.0)
    }

    /// The value as shown: "-8 dB", "100% left", "Off".
    pub fn format(&self, value: f32) -> String {
        let v = self.clamp(value);
        if self.is_off(v) {
            return "Off".to_string();
        }
        match self.kind {
            Kind::Toggle => {
                if v >= 0.5 {
                    "On".to_string()
                } else {
                    "Off".to_string()
                }
            }
            Kind::Db => format!("{} dB", number(v, 1)),
            Kind::TiltDb => {
                if v > 0.05 {
                    format!("+{} dB", number(v, 1))
                } else {
                    format!("{} dB", number(v, 1))
                }
            }
            Kind::Percent => format!("{}%", number(v, 1)),
            Kind::SignedPercent => {
                if v > 0.05 {
                    format!("+{}%", number(v, 1))
                } else {
                    format!("{}%", number(v, 1))
                }
            }
            Kind::Pan => {
                if v.abs() < 0.5 {
                    "center".to_string()
                } else if v < 0.0 {
                    format!("{}% left", number(-v, 1))
                } else {
                    format!("{}% right", number(v, 1))
                }
            }
            Kind::Hertz => format!("{} Hz", number(v, 1)),
            Kind::Seconds => format!("{} s", number(v, 2)),
            Kind::Millis => format!("{} ms", number(v, 1)),
            Kind::Ratio => format!("{}:1", number(v, 1)),
            Kind::Factor => format!("{}x", number(v, 2)),
            Kind::Scalar => number(v, 2),
            Kind::Source => {
                if v == 0.0 {
                    "Self".to_string()
                } else {
                    format!("Lane {}", number(v, 0))
                }
            }
            Kind::Shape => {
                if v < 0.5 {
                    "Low shelf".to_string()
                } else if v < 1.5 {
                    "Bell".to_string()
                } else {
                    "High shelf".to_string()
                }
            }
            Kind::NoteTime => note_label(nearest_note(v)).to_string(),
        }
    }

    /// The plain word beside the value; "" for controls without one.
    pub fn word(&self, value: f32) -> &'static str {
        let v = self.clamp(value);
        match self.control {
            Control::Level => {
                if self.is_off(v) || v < -12.0 {
                    "quiet"
                } else if v <= 3.0 {
                    "even"
                } else {
                    "loud"
                }
            }
            Control::Pan => {
                if v.abs() < 0.5 {
                    "center"
                } else if v < 0.0 {
                    "left"
                } else {
                    "right"
                }
            }
            Control::Tone => {
                if v < -1.0 {
                    "dark"
                } else if v <= 1.0 {
                    "neutral"
                } else {
                    "bright"
                }
            }
            Control::Drive => {
                if v < 10.0 {
                    "clean"
                } else if v <= 50.0 {
                    "warm"
                } else {
                    "dirty"
                }
            }
            Control::Space => {
                if self.is_off(v) || v < -30.0 {
                    "dry"
                } else if v <= -12.0 {
                    "room"
                } else {
                    "far"
                }
            }
            Control::Punch => {
                if v < -10.0 {
                    "soft"
                } else if v <= 10.0 {
                    "even"
                } else {
                    "sharp"
                }
            }
            _ => "",
        }
    }
}

/// Slider positions below this are "Off" on controls with an off state.
const OFF_ZONE: f32 = 0.02;

/// Number with at most `places` (1 or 2) decimals, without trailing zeros.
fn number(v: f32, places: u64) -> String {
    let scale: i64 = if places == 2 { 100 } else { 10 };
    let n = (v * scale as f32).round() as i64;
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    let a = if n < 0 { -n } else { n };
    out.push_str(&(a / scale).to_string());
    let frac = a % scale;
    if frac != 0 {
        out.push('.');
        if places == 2 {
            out.push_str(&(frac / 10).to_string());
            if frac % 10 != 0 {
                out.push_str(&(frac % 10).to_string());
            }
        } else {
            out.push_str(&frac.to_string());
        }
    }
    out
}

/// Inserts use identical parameter order on the lanes and master.
pub fn insert_control(master: bool, lane_control: Control) -> Control {
    if master {
        control_at(Control::MasterCompOn.index() + lane_control.index() - Control::CompOn.index())
    } else {
        lane_control
    }
}
