//! Studio window: transport, timeline, mixer, marks, recording, and takes.

use std::fs;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use retake_cli::build::{build_song, run_prepare};
use retake_cli::paths::tool_root;
use retake_mixer::{
    control_at, find_control, render_mix, save_state, write_wav, Control, Kind, MixerState, Scope,
    CONTROL_COUNT,
};
use retake_song::{
    apply_clips, apply_edit, apply_record, apply_track, atomic_write_text, create_mark, format_pitch,
    list_dir, list_marks, load_mark, load_rules, read_file_text, restore_take, save_mark, save_rules,
    set_mark_state,
    song_path, undo_mark, Beats, ClipEdit, ClipPlace, ControlPoint, Controller, Curves, Lane, Mark,
    MarkState, NewMark, Note, NoteEdit, Pattern, RecordEdit, Rule, Seconds, TrackEdit, SAMPLE_RATE,
};

use crate::audio::{EngineHandle, NO_LANE};
use crate::load::{load_studio, StudioSong};
use crate::midi::{MidiInput, MidiMsg};
use crate::settings::{load_settings, save_settings, AudioMidiSettings, MidiMapping};
use crate::synth::PreparedBank;
use crate::theme::{self, ACCENT, BG, FILL, LANES_TOP, LINE, MIXER_W, MUTED, PANEL, SIDE_W, TEXT, TRACK_BG, WAVE};
use crate::view_model::{
    bar_text, clock_text, column_peak, pan_by, zoom_at, Span, NAME_W, PEAK_HZ,
};

const LANE_FX: [Control; 12] = [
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
];

enum LoadMsg {
    Ready(StudioSong),
    Failed(String),
}

enum SideTab {
    Marks,
    Rules,
    Code,
}

struct HeldNote {
    pitch: u8,
    vel: u8,
    start_s: f32,
}

struct RecordPass {
    lane: usize,
    notes: Vec<(u8, u8, f32, f32)>,
    held: Vec<HeldNote>,
    controllers: Vec<Controller>,
}

struct NoteDrag {
    pattern: String,
    before: Note,
    start_x: f32,
    start_y: f32,
}

struct ClipDrag {
    place: ClipPlace,
    zone: u8,
    start_bar: i64,
}

pub struct StudioApp {
    song_dir: String,
    status: String,
    song: Option<StudioSong>,
    load_rx: Option<Receiver<LoadMsg>>,
    engine: EngineHandle,
    midi_ok: bool,
    midi_sources: Vec<String>,
    last_midi: String,
    midi_msgs: [u32; 64],
    midi_times: [u64; 64],
    mix_dirty: bool,
    selected_lane: usize,
    span: Span,
    tab: SideTab,
    mark_words: String,
    select: Option<(f32, f32)>,
    drag_from: Option<f32>,
    loop_on: bool,
    listen_before: bool,
    settings_open: bool,
    rack_open: bool,
    settings: AudioMidiSettings,
    midi_learn: bool,
    learn_target: Option<(u64, Control)>,
    armed: Option<usize>,
    armed_sound: String,
    recording: Option<RecordPass>,
    prep_status: String,
    prep_rx: Option<Receiver<Result<String, String>>>,
    selected_clip: Option<usize>,
    track_menu: bool,
    notice: String,
    clipboard: Option<ClipPlace>,
    undo: Vec<String>,
    mark_held_at: Option<f64>,
    note_drag: Option<NoteDrag>,
    clip_drag: Option<ClipDrag>,
    curves: Curves,
    watch_stamp: u64,
    last_watch: Instant,
    code_file: String,
    code_text: String,
    probe_s: u64,
    probe_until: Option<Instant>,
    mark_reply: String,
    lane_open: Option<usize>,
    master_open: bool,
    shot_path: Option<String>,
    shot_wait: u8,
    row_h: f32,
}

impl StudioApp {
    pub fn new(
        song_dir: String,
        engine: EngineHandle,
        midi_ok: bool,
        probe_s: u64,
        shot_path: Option<String>,
    ) -> Self {
        let settings = load_settings();
        engine
            .monitor
            .store(settings.midi_monitor, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        let dir = song_dir.clone();
        thread::spawn(move || {
            let msg = match load_studio(&dir) {
                Ok(song) => LoadMsg::Ready(song),
                Err(err) => LoadMsg::Failed(err),
            };
            let _ = tx.send(msg);
        });
        Self {
            song_dir,
            status: "Loading and rendering the song…".into(),
            song: None,
            load_rx: Some(rx),
            engine,
            midi_ok,
            midi_sources: if midi_ok {
                MidiInput::sources()
            } else {
                Vec::new()
            },
            last_midi: "—".into(),
            midi_msgs: [0; 64],
            midi_times: [0; 64],
            mix_dirty: false,
            selected_lane: 0,
            span: Span::fit(8.0),
            tab: SideTab::Marks,
            mark_words: String::new(),
            select: None,
            drag_from: None,
            loop_on: false,
            listen_before: false,
            settings_open: false,
            rack_open: false,
            settings,
            midi_learn: false,
            learn_target: None,
            armed: None,
            armed_sound: String::new(),
            recording: None,
            prep_status: String::new(),
            prep_rx: None,
            selected_clip: None,
            track_menu: false,
            notice: String::new(),
            clipboard: None,
            undo: Vec::new(),
            mark_held_at: None,
            note_drag: None,
            clip_drag: None,
            curves: Curves::default(),
            watch_stamp: 0,
            last_watch: Instant::now(),
            code_file: "song.json".into(),
            code_text: String::new(),
            probe_s,
            probe_until: None,
            mark_reply: String::new(),
            lane_open: None,
            master_open: false,
            shot_path,
            shot_wait: 0,
            row_h: 56.0,
        }
    }

    fn clip_place_of(&self, clip: &retake_song::Clip) -> Option<ClipPlace> {
        let song = self.song.as_ref()?;
        let tempo = song.loaded.song.tempo.max(1.0);
        let bpb = song.loaded.song.beats_per_bar.max(1) as f64;
        let start_s = clip.start_frame as f64 / SAMPLE_RATE as f64;
        let end_s = clip.end_frame as f64 / SAMPLE_RATE as f64;
        let bar = ((start_s * tempo / 60.0) / bpb).round() as u64 + 1;
        let bars = (((end_s - start_s) * tempo / 60.0) / bpb).round().max(1.0) as u64;
        Some(ClipPlace {
            pattern: clip.pattern.clone(),
            bar,
            skip: 0,
            bars,
        })
    }

    fn song_seconds(&self) -> f32 {
        self.song
            .as_ref()
            .map(|s| s.frames as f32 / SAMPLE_RATE as f32)
            .unwrap_or(8.0)
    }

    fn now_s(&self) -> f32 {
        self.engine.controls.position() as f32 / SAMPLE_RATE as f32
    }

    fn reload(&mut self) {
        let (tx, rx) = mpsc::channel();
        let dir = self.song_dir.clone();
        thread::spawn(move || {
            let msg = match load_studio(&dir) {
                Ok(song) => LoadMsg::Ready(song),
                Err(err) => LoadMsg::Failed(err),
            };
            let _ = tx.send(msg);
        });
        self.load_rx = Some(rx);
        self.status = "Rendering the song…".into();
    }

    fn poll_load(&mut self) {
        let Some(rx) = &self.load_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(LoadMsg::Ready(song)) => {
                self.engine.controls.apply(&song.mix, &song.lane_ids);
                self.engine
                    .controls
                    .set_tempo(song.loaded.song.tempo as f32);
                let _ = self.engine.sets.send((0, clone_set(&song.set)));
                if let Some(before) = &song.before {
                    let _ = self.engine.sets.send((1, clone_set(before)));
                }
                self.span = Span::fit(song.frames as f32 / SAMPLE_RATE as f32);
                self.status = format!(
                    "{}  ·  {} lanes  ·  take {}  ·  {:.1}s",
                    song.loaded.song.name,
                    song.lane_ids.len(),
                    song.current_take,
                    song.frames as f64 / SAMPLE_RATE as f64
                );
                if self.selected_lane >= song.lane_ids.len() {
                    self.selected_lane = 0;
                }
                self.curves = song.curves.clone();
                self.code_text = song.song_text.clone();
                self.watch_stamp = song_stamp(&song.dir);
                self.song = Some(song);
                self.load_rx = None;
                if self.probe_s > 0 {
                    self.probe_until = Some(Instant::now() + Duration::from_secs(self.probe_s));
                }
            }
            Ok(LoadMsg::Failed(err)) => {
                self.status = err;
                self.load_rx = None;
            }
            Err(_) => {}
        }
    }

    fn poll_prep(&mut self) {
        let Some(rx) = &self.prep_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(dir)) => {
                let bank = PreparedBank::load_dir(&dir);
                let ready = bank.slots.iter().filter(|s| s.len() >= 4).count();
                self.prep_status = format!("prepared {ready} keys");
                let _ = self.engine.banks.send(bank);
                self.prep_rx = None;
            }
            Ok(Err(err)) => {
                self.prep_status = err;
                self.prep_rx = None;
            }
            Err(_) => {}
        }
    }

    fn poll_midi(&mut self) {
        if !self.midi_ok {
            return;
        }
        let n = MidiInput::poll_ui(&mut self.midi_msgs, &mut self.midi_times);
        for i in 0..n {
            let msg = MidiMsg::unpack(self.midi_msgs[i]);
            self.last_midi = msg.describe();
            self.on_midi(msg);
        }
        if self.midi_sources.is_empty() {
            self.midi_sources = MidiInput::sources();
        }
    }

    fn on_midi(&mut self, msg: MidiMsg) {
        if self.settings.midi_channel > 0 {
            let ch = (msg.status & 0x0f) as u64 + 1;
            if ch != self.settings.midi_channel {
                return;
            }
        }
        if msg.kind() == 0xb0 {
            self.on_cc(msg);
        }
        if let Some(rec) = self.recording.as_mut() {
            let t = self.engine.controls.position() as f32 / SAMPLE_RATE as f32;
            if msg.is_note_on() {
                rec.held.push(HeldNote {
                    pitch: msg.d1,
                    vel: msg.d2,
                    start_s: t,
                });
            } else if msg.is_note_off() {
                if let Some(i) = rec.held.iter().position(|h| h.pitch == msg.d1) {
                    let h = rec.held.remove(i);
                    rec.notes.push((h.pitch, h.vel, h.start_s, t.max(h.start_s + 0.02)));
                }
            } else if msg.kind() == 0xb0 || msg.kind() == 0xe0 || msg.kind() == 0xd0 {
                let (name, cc, value) = if msg.kind() == 0xe0 {
                    let bend = ((msg.d2 as i32) << 7 | msg.d1 as i32) - 8192;
                    ("bend".to_string(), None, bend as f64 / 8192.0)
                } else if msg.kind() == 0xd0 {
                    ("aftertouch".to_string(), None, msg.d1 as f64 / 127.0)
                } else {
                    (format!("cc{}", msg.d1), Some(msg.d1 as u64), msg.d2 as f64 / 127.0)
                };
                let beat = self.song.as_ref().map(|s| {
                    s.loaded.song.timing().beats(Seconds { s: t as f64 }).beats
                }).unwrap_or(0.0);
                if let Some(ctrl) = rec.controllers.iter_mut().find(|c| c.name == name) {
                    ctrl.points.push(ControlPoint { beat, value });
                } else {
                    rec.controllers.push(Controller {
                        name,
                        cc,
                        points: vec![ControlPoint { beat, value }],
                    });
                }
            }
        }
    }

    fn on_cc(&mut self, msg: MidiMsg) {
        let cc = msg.d1 as u64;
        let ch = (msg.status & 0x0f) as u64 + 1;
        if self.midi_learn {
            if let Some((lane, control)) = self.learn_target {
                let spec = control.spec();
                let lane_key = if spec.scope == Scope::Master {
                    String::new()
                } else {
                    self.song
                        .as_ref()
                        .and_then(|s| s.lane_ids.get(lane as usize).cloned())
                        .unwrap_or_default()
                };
                self.settings.midi_mappings.retain(|m| {
                    !(m.control == spec.key && m.lane == lane_key)
                });
                self.settings.midi_mappings.push(MidiMapping {
                    cc,
                    channel: 0,
                    lane: lane_key,
                    control: spec.key.clone(),
                    invert: false,
                });
                save_settings(&self.settings);
                self.learn_target = None;
                self.notice = format!("Mapped CC {cc} to {}", spec.title);
            }
            return;
        }
        let Some(song) = self.song.as_mut() else {
            return;
        };
        for m in &self.settings.midi_mappings {
            if m.cc != cc {
                continue;
            }
            if m.channel != 0 && m.channel != ch {
                continue;
            }
            let scope = if m.lane.is_empty() {
                Scope::Master
            } else {
                Scope::Lane
            };
            let Some(control) = find_control(scope, &m.control) else {
                continue;
            };
            let spec = control.spec();
            let mut t = msg.d2 as f32 / 127.0;
            if m.invert {
                t = 1.0 - t;
            }
            let value = spec.min + t * (spec.max - spec.min);
            let lane = if m.lane.is_empty() {
                0
            } else if m.lane == "*" {
                self.selected_lane as u64
            } else {
                song.lane_ids.iter().position(|id| id == &m.lane).unwrap_or(0) as u64
            };
            self.engine.controls.set(lane, control, value);
            let id = if spec.scope == Scope::Master {
                ""
            } else {
                song.lane_ids.get(lane as usize).map(|s| s.as_str()).unwrap_or("")
            };
            song.mix.set_by_hand(id, control, value);
            self.mix_dirty = true;
        }
    }

    fn save_mix(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        if !self.mix_dirty {
            return;
        }
        let path = std::path::Path::new(&song.dir).join("mixer.json");
        let _ = save_state(&path.to_string_lossy(), &song.mix);
        self.mix_dirty = false;
    }

    fn toggle_play(&self) {
        if self.engine.controls.is_playing() {
            self.engine.controls.pause();
        } else {
            self.engine.controls.play();
        }
    }

    fn toggle_loop(&mut self) {
        if self.loop_on {
            self.engine.controls.clear_loop();
            self.loop_on = false;
            return;
        }
        let (a, b) = self.select.unwrap_or((self.span.t0, self.span.t0 + self.span.dur));
        let start = (a.min(b) * SAMPLE_RATE as f32) as u64;
        let end = (a.max(b) * SAMPLE_RATE as f32) as u64;
        if end > start + 960 {
            self.engine.controls.set_loop(start, end);
            self.loop_on = true;
        }
    }

    fn make_mark(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        let (a, b) = self.select.unwrap_or_else(|| {
            let t = self.now_s();
            ((t - 1.5).max(0.0), t)
        });
        let start = a.min(b);
        let end = a.max(b).max(start + 0.05);
        let lanes = if self.selected_lane < song.lane_ids.len() {
            vec![song.lane_ids[self.selected_lane].clone()]
        } else {
            Vec::new()
        };
        let words = if self.mark_words.trim().is_empty() {
            "listen here".to_string()
        } else {
            self.mark_words.trim().to_string()
        };
        match create_mark(
            &song.dir,
            &NewMark {
                start: Seconds { s: start as f64 },
                end: Seconds { s: end as f64 },
                words,
                lanes,
                param: None,
            },
        ) {
            Ok(mark) => {
                self.notice = format!("Mark {} saved", mark.id);
                self.mark_words.clear();
                if let Some(song) = self.song.as_mut() {
                    song.marks = list_marks(&song.dir).marks;
                }
            }
            Err(err) => self.notice = err.message(),
        }
    }

    fn arm_selected(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        if self.selected_lane >= song.loaded.song.lanes.len() {
            return;
        }
        let lane = &song.loaded.song.lanes[self.selected_lane];
        let sound = if self.armed_sound.is_empty() {
            lane.sounds.first().cloned().unwrap_or_default()
        } else {
            self.armed_sound.clone()
        };
        self.armed = Some(self.selected_lane);
        self.armed_sound = sound.clone();
        self.engine
            .live_lane
            .store(self.selected_lane as u64, Ordering::Relaxed);
        let dir = std::env::temp_dir()
            .join("retake-prep")
            .join(&lane.id)
            .join(&sound);
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.to_string_lossy().into_owned();
        let song_dir = song.dir.clone();
        let lane_id = lane.id.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = (|| {
                let root = tool_root().map_err(|e| e.what)?;
                let built = build_song(&root, &song_dir).map_err(|e| e.what)?;
                run_prepare(&built, &song_dir, &lane_id, &sound, &out, &[]).map_err(|e| e.what)?;
                Ok(out)
            })();
            let _ = tx.send(result);
        });
        self.prep_rx = Some(rx);
        self.prep_status = format!("preparing {}…", self.armed_sound);
    }

    fn toggle_record(&mut self) {
        if self.recording.is_some() {
            self.finish_recording();
            return;
        }
        if self.armed.is_none() {
            self.arm_selected();
        }
        let Some(lane) = self.armed.or(Some(self.selected_lane)) else {
            return;
        };
        if !self.engine.controls.is_playing() {
            self.engine.controls.play();
        }
        self.recording = Some(RecordPass {
            lane,
            notes: Vec::new(),
            held: Vec::new(),
            controllers: Vec::new(),
        });
        self.notice = "Recording MIDI…".into();
    }

    fn finish_recording(&mut self) {
        let Some(mut rec) = self.recording.take() else {
            return;
        };
        let end = self.now_s();
        for h in rec.held.drain(..) {
            rec.notes
                .push((h.pitch, h.vel, h.start_s, end.max(h.start_s + 0.02)));
        }
        if rec.notes.is_empty() {
            self.notice = "Nothing recorded.".into();
            return;
        }
        let Some(song) = &self.song else {
            return;
        };
        let timing = song.loaded.song.timing();
        let bpb = song.loaded.song.beats_per_bar.max(1);
        let beat_s = 60.0 / song.loaded.song.tempo.max(1.0);
        let mut min_s = f32::MAX;
        let mut max_s = 0.0f32;
        for n in &rec.notes {
            min_s = min_s.min(n.2);
            max_s = max_s.max(n.3);
        }
        let start_bar = ((min_s / (beat_s as f32 * bpb as f32)).floor() as u64 + 1).max(1);
        let end_bar = ((max_s / (beat_s as f32 * bpb as f32)).ceil() as u64).max(start_bar);
        let bars = end_bar - start_bar + 1;
        let origin = (start_bar - 1) as f64 * bpb as f64;
        let lane = &song.loaded.song.lanes[rec.lane.min(song.loaded.song.lanes.len() - 1)];
        let mut notes = Vec::new();
        for (pitch, vel, start_s, end_s) in rec.notes {
            let start_beats = timing.beats(Seconds { s: start_s as f64 }).beats - origin;
            let len_beats = ((end_s - start_s) as f64 / beat_s).max(0.05);
            let bar = (start_beats / bpb as f64).floor() as u64 + 1;
            let beat_in = start_beats - (bar - 1) as f64 * bpb as f64;
            let beat = beat_in.floor() as u64 + 1;
            let sixteenth = ((beat_in.fract()) * 4.0).floor() as u64 + 1;
            notes.push(Note {
                at: format!("{bar}.{beat}.{sixteenth}"),
                len: (len_beats * 4.0).max(0.25),
                sound: Some(if self.armed_sound.is_empty() {
                    lane.sounds.first().cloned().unwrap_or_default()
                } else {
                    self.armed_sound.clone()
                }),
                pitch: Some(format_pitch(pitch as u64, false)),
                level: Some(retake_song::Db {
                    db: -12.0 + (vel as f64 / 127.0) * 12.0,
                }),
                from: None,
                vowel: None,
                shift: None,
                hand: Some(true),
                off: None,
            });
        }
        let name = next_rec_name(&song.loaded.song, &lane.id);
        let pattern = Pattern {
            name: name.clone(),
            lane: lane.id.clone(),
            bars,
            swing: None,
            notes,
            controllers: rec.controllers,
        };
        let edit = RecordEdit {
            pattern,
            clips: ClipEdit {
                removed: Vec::new(),
                added: vec![ClipPlace {
                    pattern: name,
                    bar: start_bar,
                    skip: 0,
                    bars,
                }],
                restore: None,
            },
            undo: false,
            restore: None,
        };
        match apply_record(&song.song_text, &edit) {
            Ok(done) => {
                self.notice = "Recording written to song.json".into();
                self.write_song(done.text);
            }
            Err(err) => self.notice = err.message(),
        }
    }

    fn add_track(&mut self, id: &str, name: &str, sounds: &[&str]) {
        let Some(song) = &self.song else {
            return;
        };
        let mut lane_id = id.to_string();
        let mut n = 2u64;
        while song.lane_ids.iter().any(|x| x == &lane_id) {
            lane_id = format!("{id}_{n}");
            n += 1;
        }
        let edit = TrackEdit {
            add: true,
            lane: Lane {
                id: lane_id,
                name: name.to_string(),
                sounds: sounds.iter().map(|s| s.to_string()).collect(),
            },
            index: song.lane_ids.len() as u64,
            patterns: Vec::new(),
            clips: Vec::new(),
            restore: None,
        };
        match apply_track(&song.song_text, &edit) {
            Ok(done) => {
                self.track_menu = false;
                self.write_song(done.text);
            }
            Err(err) => self.notice = err.message(),
        }
    }

    fn delete_selected_track(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        if song.lane_ids.len() <= 1 || self.selected_lane >= song.loaded.song.lanes.len() {
            self.notice = "A song needs at least one track.".into();
            return;
        }
        let lane = song.loaded.song.lanes[self.selected_lane].clone();
        let edit = TrackEdit {
            add: false,
            lane,
            index: self.selected_lane as u64,
            patterns: Vec::new(),
            clips: Vec::new(),
            restore: None,
        };
        match apply_track(&song.song_text, &edit) {
            Ok(done) => self.write_song(done.text),
            Err(err) => self.notice = err.message(),
        }
    }

    fn export_mix(&mut self) {
        let Some(song) = &self.song else {
            return;
        };
        let samples = render_mix(
            &song.set,
            &song.mix,
            &song.lane_ids,
            song.loaded.song.tempo as f32,
            48_000,
        );
        let path = std::path::Path::new(&song.dir).join("export.wav");
        match write_wav(&path.to_string_lossy(), &samples) {
            Ok(()) => self.notice = format!("Wrote {}", path.display()),
            Err(err) => self.notice = format!("export failed ({err})"),
        }
    }

    fn apply_note_edit(&mut self, pattern: &str, before: Note, after: Note) {
        let Some(song) = &self.song else {
            return;
        };
        let edit = NoteEdit {
            pattern: pattern.to_string(),
            before,
            after,
            restore: None,
        };
        match apply_edit(&song.song_text, &edit) {
            Ok(done) => self.write_song(done.text),
            Err(err) => self.notice = err.message(),
        }
    }

    fn write_song(&mut self, text: String) {
        let Some(song) = &self.song else {
            return;
        };
        self.undo.push(song.song_text.clone());
        if let Err(err) = atomic_write_text(&song_path(&song.dir), &text) {
            self.notice = err.message();
            return;
        }
        self.reload();
    }

    fn undo_song(&mut self) {
        let Some(prev) = self.undo.pop() else {
            self.notice = "Nothing to undo.".into();
            return;
        };
        let Some(song) = &self.song else {
            return;
        };
        if atomic_write_text(&song_path(&song.dir), &prev).is_ok() {
            self.reload();
        }
    }

    fn selected_place(&self) -> Option<ClipPlace> {
        let song = self.song.as_ref()?;
        let clip = song.clips.get(self.selected_clip?)?;
        let i = song
            .loaded
            .song
            .arrangement
            .iter()
            .position(|p| p.pattern == clip.pattern)?;
        Some(song.loaded.song.clip(&song.loaded.song.arrangement[i]))
    }

    fn playhead_bar(&self) -> u64 {
        let Some(song) = &self.song else {
            return 1;
        };
        let beats = song
            .loaded
            .song
            .timing()
            .beats(Seconds {
                s: self.now_s() as f64,
            })
            .beats;
        (beats / song.loaded.song.beats_per_bar.max(1) as f64).floor() as u64 + 1
    }

    fn edit_clips(&mut self, edit: ClipEdit) {
        let Some(song) = &self.song else {
            return;
        };
        match apply_clips(&song.song_text, &edit) {
            Ok(done) => self.write_song(done.text),
            Err(err) => self.notice = err.message(),
        }
    }

    fn copy_clip(&mut self) {
        self.clipboard = self.selected_place();
        if self.clipboard.is_some() {
            self.notice = "Clip copied.".into();
        }
    }

    fn paste_clip(&mut self) {
        let Some(mut place) = self.clipboard.clone() else {
            return;
        };
        place.bar = self.playhead_bar();
        self.edit_clips(ClipEdit {
            removed: Vec::new(),
            added: vec![place],
            restore: None,
        });
    }

    fn duplicate_clip(&mut self) {
        let Some(mut place) = self.selected_place() else {
            return;
        };
        place.bar += place.bars.max(1);
        self.edit_clips(ClipEdit {
            removed: Vec::new(),
            added: vec![place],
            restore: None,
        });
    }

    fn cut_clip(&mut self) {
        let Some(place) = self.selected_place() else {
            return;
        };
        self.clipboard = Some(place.clone());
        self.edit_clips(ClipEdit {
            removed: vec![place],
            added: Vec::new(),
            restore: None,
        });
    }

    fn split_clip(&mut self) {
        let Some(place) = self.selected_place() else {
            return;
        };
        let bar = self.playhead_bar();
        if bar <= place.bar || bar >= place.bar + place.bars {
            self.notice = "Move the playhead inside the clip to split it.".into();
            return;
        }
        let left_bars = bar - place.bar;
        let right = ClipPlace {
            pattern: place.pattern.clone(),
            bar,
            skip: place.skip + left_bars,
            bars: place.bars - left_bars,
        };
        let left = ClipPlace {
            bars: left_bars,
            ..place.clone()
        };
        self.edit_clips(ClipEdit {
            removed: vec![place],
            added: vec![left, right],
            restore: None,
        });
    }
}

fn song_stamp(dir: &str) -> u64 {
    let mut stamp = 0u64;
    let mut add = |path: &std::path::Path| {
        if let Ok(meta) = fs::metadata(path) {
            if let Ok(modified) = meta.modified() {
                if let Ok(dur) = modified.duration_since(SystemTime::UNIX_EPOCH) {
                    stamp ^= dur.as_millis() as u64;
                    stamp = stamp.wrapping_mul(16777619);
                }
            }
            stamp ^= meta.len();
        }
    };
    add(&std::path::Path::new(dir).join("song.json"));
    add(&std::path::Path::new(dir).join("mixer.json"));
    add(&std::path::Path::new(dir).join("rules.json"));
    let instruments = std::path::Path::new(dir).join("instruments");
    if let Ok(entries) = fs::read_dir(&instruments) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                add(&path);
            }
        }
    }
    let marks = std::path::Path::new(dir).join("marks");
    if let Ok(entries) = fs::read_dir(&marks) {
        for entry in entries.flatten() {
            add(&entry.path());
        }
    }
    stamp
}

fn clone_set(set: &retake_mixer::LaneSet) -> retake_mixer::LaneSet {
    retake_mixer::LaneSet {
        frames: set.frames,
        lanes: set.lanes.clone(),
        kicks: set.kicks.clone(),
        trim_db: set.trim_db,
    }
}

fn next_rec_name(song: &retake_song::Song, lane: &str) -> String {
    let mut n = 1u64;
    loop {
        let name = format!("{lane} rec {n}");
        if song.pattern_index(&name).is_none() {
            return name;
        }
        n += 1;
    }
}

fn mark_color(state: MarkState) -> Color32 {
    match state {
        MarkState::Draft => Color32::from_rgb(214, 176, 74),
        MarkState::Working => Color32::from_rgb(90, 168, 232),
        MarkState::Question => Color32::from_rgb(186, 122, 214),
        MarkState::Ready => Color32::from_rgb(122, 196, 122),
        MarkState::Kept => Color32::from_rgb(90, 196, 186),
        MarkState::Rejected => Color32::from_rgb(160, 160, 176),
        MarkState::Stuck => Color32::from_rgb(232, 122, 90),
    }
}

impl eframe::App for StudioApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_load();
        self.poll_prep();
        self.poll_midi();
        self.engine.drain_retired();
        ctx.request_repaint_after(Duration::from_millis(16));
        let typing = ctx.egui_wants_keyboard_input();
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight)) {
            let dir = if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                1.0
            } else {
                -1.0
            };
            let bar = ctx.input(|i| i.modifiers.shift);
            if let Some(song) = &self.song {
                let step = if bar {
                    song.loaded.song.beats_per_bar.max(1) as f32
                } else {
                    1.0
                };
                let beat_s = 60.0 / song.loaded.song.tempo.max(1.0) as f32;
                let t = (self.now_s() + dir * step * beat_s).clamp(0.0, self.song_seconds());
                self.engine.controls.seek((t * SAMPLE_RATE as f32) as u64);
            }
        }
        self.watch_files();
        self.poll_shot(ctx);
        if let Some(until) = self.probe_until {
            if Instant::now() >= until {
                let s = self.engine.stats();
                println!(
                    "probe frames={} underruns={} rate={} device={}",
                    s.frames_out, s.underruns, s.device_rate, self.engine.device_name
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                self.probe_until = None;
            } else if !self.engine.controls.is_playing() && self.song.is_some() {
                self.engine.controls.play();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Home)) {
            self.engine.controls.seek(0);
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::L)) {
            self.toggle_loop();
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.toggle_record();
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Z)) {
            self.span = Span::fit(self.song_seconds());
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::G)) {
            self.span = zoom_at(self.span, 1.25, 0.5, self.song_seconds());
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::H)) {
            self.span = zoom_at(self.span, 0.8, 0.5, self.song_seconds());
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::B)) {
            self.listen_before = !self.listen_before;
            self.engine
                .controls
                .select_set(if self.listen_before { 1 } else { 0 });
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::M)) {
            self.mark_held_at = Some(ctx.input(|i| i.time));
        }
        if !typing && ctx.input(|i| i.key_released(egui::Key::M)) {
            if let Some(start) = self.mark_held_at.take() {
                if ctx.input(|i| i.time) - start >= 1.5 {
                    self.make_mark();
                } else {
                    self.notice = "Hold M for 1.5 seconds to mark.".into();
                }
            }
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            self.undo_song();
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::C)) {
            self.copy_clip();
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::V)) {
            self.paste_clip();
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
            self.duplicate_clip();
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::X)) {
            self.cut_clip();
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::T)) {
            self.split_clip();
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::X) && !i.modifiers.command) {
            self.undo_song();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_open = false;
            self.rack_open = false;
            self.track_menu = false;
            self.midi_learn = false;
        }
        let zoom = ctx.input(|i| i.smooth_scroll_delta.y);
        if zoom.abs() > 0.1 && ctx.input(|i| i.modifiers.ctrl) {
            let factor = if zoom > 0.0 { 0.9 } else { 1.1 };
            self.span = zoom_at(self.span, factor, 0.5, self.song_seconds());
        } else if zoom.abs() > 0.1 {
            self.span = pan_by(self.span, -zoom * 0.01, self.song_seconds());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        theme::apply(ui.ctx());
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG);

        egui::Panel::top("top")
            .exact_size(theme::TOP_H)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(16.0);
                    let name = self
                        .song
                        .as_ref()
                        .map(|s| s.loaded.song.name.clone())
                        .unwrap_or_else(|| "Retake".into());
                    ui.label(egui::RichText::new(name).size(15.0).color(TEXT).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        if theme::text_button(ui, "Export", false).clicked() {
                            self.export_mix();
                        }
                        if theme::text_button(ui, "Settings", self.settings_open).clicked() {
                            self.settings_open = !self.settings_open;
                        }
                        if theme::text_button(ui, "Add track", self.track_menu).clicked() {
                            self.track_menu = !self.track_menu;
                        }
                        if let Some(song) = &self.song {
                            ui.label(
                                egui::RichText::new(format!("Take {}", song.current_take))
                                    .size(13.0)
                                    .color(MUTED),
                            );
                        }
                    });
                });
            });

        egui::Panel::bottom("transport")
            .exact_size(theme::TRANSPORT_H)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(16.0);
                    if theme::text_button(ui, "|<<", false).clicked() {
                        self.engine.controls.pause();
                        self.engine.controls.seek(0);
                    }
                    let playing = self.engine.controls.is_playing();
                    if theme::play_disc(ui, playing).clicked() {
                        self.toggle_play();
                    }
                    if theme::record_disc(ui, self.recording.is_some()).clicked() {
                        self.toggle_record();
                    }
                    if theme::text_button(ui, "Loop", self.loop_on).clicked() {
                        self.toggle_loop();
                    }
                    let pos = self.engine.controls.position() as f32 / SAMPLE_RATE as f32;
                    egui::Frame::new()
                        .fill(FILL)
                        .stroke(Stroke::new(1.0, theme::TRACK))
                        .corner_radius(14.0)
                        .inner_margin(egui::Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if let Some(song) = &self.song {
                                    ui.label(
                                        egui::RichText::new(bar_text(
                                            song.loaded.song.tempo,
                                            song.loaded.song.beats_per_bar,
                                            pos,
                                        ))
                                        .font(theme::clock_font())
                                        .color(TEXT),
                                    );
                                }
                                ui.label(egui::RichText::new(clock_text(pos)).size(13.0).color(MUTED));
                                if ui.available_width() > 180.0 {
                                    if let Some(song) = &self.song {
                                        ui.label(
                                            egui::RichText::new(format!("{} BPM", song.loaded.song.tempo.round() as u64))
                                                .size(13.0)
                                                .color(MUTED),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("{}/4", song.loaded.song.beats_per_bar))
                                                .size(13.0)
                                                .color(MUTED),
                                        );
                                    }
                                }
                            });
                        });
                    let held = self.mark_held_at.is_some();
                    let mark = theme::mark_button(ui, held);
                    if mark.is_pointer_button_down_on() {
                        if self.mark_held_at.is_none() {
                            self.mark_held_at = Some(ui.input(|i| i.time));
                        }
                    } else if held {
                        if let Some(start) = self.mark_held_at.take() {
                            if ui.input(|i| i.time) - start >= 1.5 {
                                self.make_mark();
                            }
                        }
                    }
                    if self.song.as_ref().and_then(|s| s.before.as_ref()).is_some() {
                        if theme::text_button(ui, if self.listen_before { "Before" } else { "Now" }, true).clicked() {
                            self.listen_before = !self.listen_before;
                            self.engine
                                .controls
                                .select_set(if self.listen_before { 1 } else { 0 });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(16.0);
                        if theme::text_button(ui, "+", false).clicked() {
                            self.span = zoom_at(self.span, 0.8, 0.5, self.song_seconds());
                        }
                        if theme::text_button(ui, "Fit", false).clicked() {
                            self.span = Span::fit(self.song_seconds());
                        }
                        if theme::text_button(ui, "-", false).clicked() {
                            self.span = zoom_at(self.span, 1.25, 0.5, self.song_seconds());
                        }
                        if !self.notice.is_empty() {
                            ui.label(egui::RichText::new(&self.notice).size(12.0).color(MUTED));
                        }
                    });
                });
            });

        egui::Panel::right("side")
            .exact_size(SIDE_W)
            .show_separator_line(true)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(8, 10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    if theme::text_button(ui, "Marks", matches!(self.tab, SideTab::Marks)).clicked() {
                        self.tab = SideTab::Marks;
                    }
                    if theme::text_button(ui, "Rules", matches!(self.tab, SideTab::Rules)).clicked() {
                        self.tab = SideTab::Rules;
                    }
                    if theme::text_button(ui, "Code", matches!(self.tab, SideTab::Code)).clicked() {
                        self.tab = SideTab::Code;
                    }
                });
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    SideTab::Marks => self.draw_marks(ui),
                    SideTab::Rules => self.draw_rules(ui),
                    SideTab::Code => self.draw_code(ui),
                });
            });

        egui::Panel::left("mixer")
            .exact_size(MIXER_W)
            .show_separator_line(true)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ui, |ui| {
                self.draw_mixer(ui);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ui, |ui| {
                self.draw_timeline(ui);
                self.draw_lower(ui);
                if self.rack_open {
                    self.draw_rack(ui);
                }
            });

        if self.settings_open {
            let mut settings_open = self.settings_open;
            egui::Window::new("Settings")
                .open(&mut settings_open)
                .show(ui.ctx(), |ui| {
                    ui.checkbox(&mut self.settings.midi_monitor, "MIDI monitor");
                    ui.checkbox(&mut self.settings.rec_click, "Record click");
                    ui.horizontal(|ui| {
                        ui.label("MIDI channel (0 = all)");
                        ui.add(egui::DragValue::new(&mut self.settings.midi_channel).range(0..=16));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Audio device");
                        ui.text_edit_singleline(&mut self.settings.audio_device);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Buffer frames");
                        ui.add(egui::DragValue::new(&mut self.settings.buffer_frames).range(64..=512));
                    });
                    ui.horizontal(|ui| {
                        ui.label("MIDI device");
                        egui::ComboBox::from_id_salt("midi-device")
                            .selected_text(if self.settings.midi_device.is_empty() {
                                "All inputs"
                            } else {
                                &self.settings.midi_device
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.settings.midi_device, String::new(), "All inputs");
                                for name in &self.midi_sources {
                                    ui.selectable_value(&mut self.settings.midi_device, name.clone(), name);
                                }
                            });
                    });
                    if ui.button("Save settings").clicked() {
                        self.engine
                            .monitor
                            .store(self.settings.midi_monitor, Ordering::Relaxed);
                        self.engine
                            .configure(&self.settings.audio_device, self.settings.buffer_frames);
                        if !self.settings.midi_device.is_empty() {
                            MidiInput::set_source(&self.settings.midi_device);
                        }
                        save_settings(&self.settings);
                    }
                    ui.separator();
                    ui.label("MIDI mappings");
                    let mut remove = None;
                    for (i, m) in self.settings.midi_mappings.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "CC {}  {}  {}",
                                m.cc,
                                if m.lane.is_empty() { "master" } else { &m.lane },
                                m.control
                            ));
                            if ui.button("x").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        self.settings.midi_mappings.remove(i);
                        save_settings(&self.settings);
                    }
                });
            self.settings_open = settings_open;
        }

        if self.track_menu {
            let mut track_menu = self.track_menu;
            egui::Window::new("Add track")
                .open(&mut track_menu)
                .show(ui.ctx(), |ui| {
                    let templates: [(&str, &str, &[&str]); 7] = [
                        ("synth_bass", "Synth Bass", &["rt_moog_bass", "rt_moog_growl"]),
                        ("lead", "Lead", &["rt_moog_lead", "rt_wt_lead"]),
                        ("synth", "Synth", &["rt_juno_pad", "rt_juno_strings"]),
                        ("keys", "Keys", &["rt_epiano", "rt_organ_jazz"]),
                        ("wavetable", "Wavetable", &["rt_wt_velvet", "rt_wt_acid"]),
                        ("choir", "Choir", &["rt_choir_aah", "rt_strata_glass"]),
                        ("drums", "Drums", &["rt_kick", "rt_snare", "rt_hat"]),
                    ];
                    for (id, name, sounds) in templates {
                        if ui.button(name).clicked() {
                            self.add_track(id, name, sounds);
                        }
                    }
                    if ui.button("Delete selected track").clicked() {
                        self.delete_selected_track();
                    }
                });
            self.track_menu = track_menu;
        }
    }

    fn on_exit(&mut self) {
        self.save_mix();
        save_settings(&self.settings);
        self.engine.controls.pause();
        self.engine.live_lane.store(NO_LANE, Ordering::Relaxed);
    }
}

impl StudioApp {
    fn draw_timeline(&mut self, ui: &mut egui::Ui) {
        let Some(song) = self.song.as_ref() else {
            ui.label("Waiting for song.json…");
            return;
        };
        let song_s = song.frames as f32 / SAMPLE_RATE as f32;
        let avail = ui.available_size();
        let lane_h = if self.row_h > 0.0 {
            self.row_h
        } else {
            ((avail.y - LANES_TOP - theme::LOWER_H) / song.lane_ids.len().max(1) as f32).clamp(32.0, 96.0)
        };
        let wave_h = theme::MIX_H;
        let head_h = theme::SECTIONS_H;
        let height = LANES_TOP + song.lane_ids.len() as f32 * lane_h;
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(avail.x, height.max(avail.y - self.lower_h())),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        let time_left = rect.left() + NAME_W;
        let time_w = (rect.right() - time_left).max(1.0);

        // sections
        let mut bar = 1u64;
        let beat_s = 60.0 / song.loaded.song.tempo.max(1.0);
        for section in &song.loaded.song.sections {
            let t0 = ((bar - 1) * song.loaded.song.beats_per_bar) as f32 * beat_s as f32;
            let t1 = t0 + (section.bars * song.loaded.song.beats_per_bar) as f32 * beat_s as f32;
            let x0 = time_left + self.span.x(t0, time_w);
            let _x1 = time_left + self.span.x(t1, time_w);
            painter.text(
                Pos2::new(x0 + 4.0, rect.top() + head_h * 0.5),
                egui::Align2::LEFT_CENTER,
                &section.name,
                egui::FontId::proportional(12.0),
                TEXT,
            );
            bar += section.bars;
        }

        // bars
        let bars_top = rect.top() + theme::SECTIONS_H;
        let bars = song.loaded.song.bars().max(1);
        for b in 0..=bars {
            let t = (b * song.loaded.song.beats_per_bar) as f32 * beat_s as f32;
            let x = time_left + self.span.x(t, time_w);
            if x >= time_left && x <= rect.right() {
                painter.line_segment(
                    [Pos2::new(x, bars_top), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0, LINE),
                );
                painter.text(
                    Pos2::new(x + 2.0, bars_top + 12.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{}", b + 1),
                    egui::FontId::proportional(10.0),
                    MUTED,
                );
            }
        }

        // mix waveform
        let wave_top = rect.top() + theme::SECTIONS_H + theme::BARS_H + theme::MARKS_H;
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), wave_top), Pos2::new(rect.right(), wave_top + wave_h)),
            0.0,
            TRACK_BG,
        );
        {
            let cols = ((time_w / 2.0).floor() as usize).clamp(8, 480);
            let col_w = time_w / cols as f32;
            let mut top = vec![0.0f32; cols + 1];
            let mut most = 0.002f32;
            for c in 0..=cols {
                let t = self.span.time(c as f32 * col_w, time_w);
                let mut peak = 0.0f32;
                for peaks in &song.peaks {
                    peak = peak.max(column_peak(peaks, t, self.span.dur * col_w / time_w));
                }
                top[c] = peak;
                most = most.max(peak);
            }
            let mut half = vec![0.0f32; cols + 1];
            for c in 0..=cols {
                let a = top[c.saturating_sub(1)];
                let b = top[(c + 1).min(cols)];
                half[c] = 1.0 + 32.0 * ((a + 2.0 * top[c] + b) / 4.0 / most).min(1.0);
            }
            let mid = wave_top + wave_h * 0.5;
            for c in 0..cols {
                let x0 = time_left + c as f32 * col_w;
                let x1 = x0 + col_w;
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x0, mid - half[c]),
                        Pos2::new(x1, mid - half[c + 1]),
                        Pos2::new(x1, mid),
                        Pos2::new(x0, mid),
                    ],
                    WAVE,
                    Stroke::NONE,
                ));
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x0, mid),
                        Pos2::new(x1, mid),
                        Pos2::new(x1, mid + half[c + 1]),
                        Pos2::new(x0, mid + half[c]),
                    ],
                    WAVE.gamma_multiply(0.72),
                    Stroke::NONE,
                ));
            }
        }

        let lanes_top = wave_top + wave_h;
        for (i, name) in song.lane_names.iter().enumerate() {
            let y = lanes_top + i as f32 * lane_h;
            let row = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), lane_h));
            let bg = if i == self.selected_lane || self.lane_open == Some(i) {
                FILL
            } else {
                theme::lane_floor(i)
            };
            painter.rect_filled(row, 0.0, bg);
            let _ = name;
            if let Some(peaks) = song.peaks.get(i) {
                let cols = time_w as usize;
                for c in 0..cols {
                    let t = self.span.time(c as f32, time_w);
                    let p = column_peak(peaks, t, self.span.dur / time_w).clamp(0.0, 1.0);
                    let h = p * (lane_h - 16.0);
                    painter.line_segment(
                        [
                            Pos2::new(time_left + c as f32, row.center().y - h * 0.5),
                            Pos2::new(time_left + c as f32, row.center().y + h * 0.5),
                        ],
                        Stroke::new(1.0, WAVE.gamma_multiply(0.35)),
                    );
                }
            }
            let lane_id = &song.lane_ids[i];
            for (ci, clip) in song.clips.iter().enumerate() {
                if clip.lane != *lane_id {
                    continue;
                }
                let t0 = clip.start_frame as f32 / SAMPLE_RATE as f32;
                let t1 = clip.end_frame as f32 / SAMPLE_RATE as f32;
                let x0 = time_left + self.span.x(t0, time_w);
                let x1 = time_left + self.span.x(t1, time_w);
                if x1 < time_left || x0 > rect.right() {
                    continue;
                }
                let clip_rect = Rect::from_min_max(
                    Pos2::new(x0 + 1.0, row.top() + 8.0),
                    Pos2::new((x1 - 1.0).max(x0 + 4.0), row.bottom() - 8.0),
                );
                painter.rect_filled(clip_rect, 7.0, theme::lane_area(i));
                let head = if lane_h >= 44.0 { 15.0 } else { 0.0 };
                if head > 0.0 {
                    let name_bar = Rect::from_min_max(
                        clip_rect.left_top(),
                        Pos2::new(clip_rect.right(), (clip_rect.top() + head).min(clip_rect.bottom())),
                    );
                    painter.rect_filled(name_bar, 7.0, theme::lane_head(i));
                    painter.text(
                        name_bar.left_center() + Vec2::new(6.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        clip_title(&clip.pattern, name),
                        egui::FontId::proportional(11.0),
                        TEXT,
                    );
                }
                if self.selected_clip == Some(ci) {
                    painter.rect_stroke(clip_rect, 7.0, Stroke::new(1.5, TEXT), egui::StrokeKind::Inside);
                }
                if let Some(pi) = song.loaded.song.pattern_index(&clip.pattern) {
                    let pattern = &song.loaded.song.patterns[pi as usize];
                    let clip_s = (clip.end_frame - clip.start_frame) as f32 / SAMPLE_RATE as f32;
                    for note in &pattern.notes {
                        if note.off == Some(true) {
                            continue;
                        }
                        let Ok(pos) = song.loaded.song.timing().parse_position(&note.at) else {
                            continue;
                        };
                        let t0 = clip.start_frame as f32 / SAMPLE_RATE as f32
                            + (pos.beats as f32) * (60.0 / song.loaded.song.tempo.max(1.0) as f32);
                        let len_s = (note.len as f32) * 0.25 * (60.0 / song.loaded.song.tempo.max(1.0) as f32);
                        if t0 > clip.start_frame as f32 / SAMPLE_RATE as f32 + clip_s {
                            continue;
                        }
                        let nx0 = time_left + self.span.x(t0, time_w);
                        let nx1 = time_left + self.span.x(t0 + len_s.max(0.03), time_w);
                        let pitch = note.pitch.as_deref().and_then(retake_song::parse_pitch).unwrap_or(60.0);
                        let ny = clip_rect.bottom() - 4.0 - ((pitch.min(96.0) as f32) / 96.0) * (clip_rect.height() - 8.0);
                        let note_rect = Rect::from_min_max(
                            Pos2::new(nx0, ny - 3.0),
                            Pos2::new(nx1.max(nx0 + 3.0), ny + 3.0),
                        );
                        painter.rect_filled(note_rect.expand(2.0), 3.0, theme::lane_hue(i).gamma_multiply(0.22));
                        painter.rect_filled(note_rect, 2.0, theme::lane_hue(i));
                    }
                }
            }
        }

        if self.selected_lane < song.lane_ids.len() {
            let lane = &song.lane_ids[self.selected_lane];
            let y = lanes_top + self.selected_lane as f32 * lane_h;
            for curve in &self.curves.curves {
                if !curve.event.starts_with(&format!("{lane}/")) {
                    continue;
                }
                let mut last: Option<Pos2> = None;
                for p in &curve.points {
                    let x = time_left + self.span.x(p.t as f32, time_w);
                    let yy = y + lane_h - 6.0 - (p.v as f32).clamp(0.0, 1.0) * (lane_h - 12.0);
                    let pt = Pos2::new(x, yy);
                    if let Some(prev) = last {
                        painter.line_segment([prev, pt], Stroke::new(1.0, theme::lane_hue(self.selected_lane)));
                    }
                    last = Some(pt);
                }
            }
        }

        let marks_top = rect.top() + theme::SECTIONS_H + theme::BARS_H;
        for mark in &song.marks {
            let t0 = mark.range.seconds.first().map(|s| s.s as f32).unwrap_or(0.0);
            let t1 = mark.range.seconds.get(1).map(|s| s.s as f32).unwrap_or(t0 + 0.2);
            let x0 = time_left + self.span.x(t0, time_w);
            let x1 = time_left + self.span.x(t1, time_w);
            let ink = if matches!(mark.state, MarkState::Stuck) {
                theme::RED
            } else {
                ACCENT
            };
            painter.circle_filled(
                Pos2::new((x0 + x1) * 0.5, marks_top + theme::MARKS_H * 0.5),
                8.0,
                ink,
            );
            painter.text(
                Pos2::new((x0 + x1) * 0.5, marks_top + theme::MARKS_H * 0.5),
                egui::Align2::CENTER_CENTER,
                format!("{}", mark.id),
                egui::FontId::proportional(10.0),
                BG,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x0, lanes_top),
                    Pos2::new(x1.max(x0 + 2.0), rect.bottom()),
                ),
                0.0,
                ink.gamma_multiply(0.10),
            );
        }

        if let Some((a, b)) = self.select {
            let x0 = time_left + self.span.x(a.min(b), time_w);
            let x1 = time_left + self.span.x(a.max(b), time_w);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom())),
                0.0,
                TEXT.gamma_multiply(0.06),
            );
        }

        let play_x = time_left + self.span.x(self.now_s(), time_w);
        painter.line_segment(
            [Pos2::new(play_x, rect.top()), Pos2::new(play_x, rect.bottom())],
            Stroke::new(1.0, TEXT),
        );

        if response.drag_started() {
            if let Some(pointer) = response.interact_pointer_pos() {
                if pointer.x >= time_left {
                    let t = self.span.time(pointer.x - time_left, time_w);
                    let frame = (t * SAMPLE_RATE as f32) as u64;
                    if pointer.y >= lanes_top {
                        let lane = ((pointer.y - lanes_top) / lane_h).floor() as usize;
                        if let Some(song) = self.song.as_ref() {
                            if let Some((ci, clip)) = song.clips.iter().enumerate().find(|(_, c)| {
                                song.lane_ids.get(lane).map(|id| id == &c.lane).unwrap_or(false)
                                    && frame >= c.start_frame
                                    && frame < c.end_frame
                            }) {
                                self.selected_clip = Some(ci);
                                self.selected_lane = lane;
                                if let Some(pi) = song.loaded.song.pattern_index(&clip.pattern) {
                                    let pattern = &song.loaded.song.patterns[pi as usize];
                                    for note in &pattern.notes {
                                        let Ok(pos) = song.loaded.song.timing().parse_position(&note.at) else {
                                            continue;
                                        };
                                        let t0 = clip.start_frame as f32 / SAMPLE_RATE as f32
                                            + (pos.beats as f32) * (60.0 / song.loaded.song.tempo.max(1.0) as f32);
                                        let nx = time_left + self.span.x(t0, time_w);
                                        if (pointer.x - nx).abs() < 8.0 {
                                            self.note_drag = Some(NoteDrag {
                                                pattern: pattern.name.clone(),
                                                before: note.clone(),
                                                start_x: pointer.x,
                                                start_y: pointer.y,
                                            });
                                            break;
                                        }
                                    }
                                }
                                if self.note_drag.is_none() {
                                    if let Some(place) = self.clip_place_of(clip) {
                                        let x0 = time_left + self.span.x(clip.start_frame as f32 / SAMPLE_RATE as f32, time_w);
                                        let x1 = time_left + self.span.x(clip.end_frame as f32 / SAMPLE_RATE as f32, time_w);
                                        let zone = if (pointer.x - x0).abs() < 8.0 {
                                            1
                                        } else if (pointer.x - x1).abs() < 8.0 {
                                            2
                                        } else {
                                            0
                                        };
                                        self.clip_drag = Some(ClipDrag {
                                            start_bar: place.bar as i64,
                                            place: place.clone(),
                                            zone,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    if self.clip_drag.is_none() && self.note_drag.is_none() {
                        self.drag_from = Some(t);
                    }
                }
            }
        }
        if response.dragged() {
            if let (Some(from), Some(pointer)) = (self.drag_from, response.interact_pointer_pos()) {
                let t = self.span.time(pointer.x - time_left, time_w);
                self.select = Some((from, t));
            }
        }
        let mut pending_note: Option<(String, Note, Note)> = None;
        let mut pending_clip: Option<ClipEdit> = None;
        if response.drag_stopped() {
            if let (Some(drag), Some(pointer)) = (self.note_drag.take(), response.interact_pointer_pos()) {
                let dx = pointer.x - drag.start_x;
                let dy = pointer.y - drag.start_y;
                let mut after = drag.before.clone();
                if let Some(song) = self.song.as_ref() {
                    let sixteenth = 0.25 * 60.0 / song.loaded.song.tempo.max(1.0);
                    let steps = (self.span.dur / (ui.available_width() - NAME_W).max(1.0) * dx / sixteenth as f32).round() as i64;
                    if steps != 0 {
                        if let Ok(pos) = song.loaded.song.timing().parse_position(&after.at) {
                            let six = ((pos.beats * 4.0).round() as i64 + steps).max(0);
                            let bpb = song.loaded.song.beats_per_bar.max(1) as i64;
                            let bar = six / (bpb * 4) + 1;
                            let rem = six % (bpb * 4);
                            let beat = rem / 4 + 1;
                            let sxt = rem % 4 + 1;
                            after.at = format!("{bar}.{beat}.{sxt}");
                        }
                    }
                }
                if dy.abs() > 6.0 {
                    if let Some(p) = after.pitch.as_deref().and_then(retake_song::parse_pitch) {
                        let next = (p as i64 - (dy / 6.0).round() as i64).clamp(0, 127) as u64;
                        after.pitch = Some(format_pitch(next, false));
                    }
                }
                after.hand = Some(true);
                if after.at != drag.before.at || after.pitch != drag.before.pitch {
                    pending_note = Some((drag.pattern, drag.before, after));
                }
            }
            if let (Some(drag), Some(pointer)) = (self.clip_drag.take(), response.interact_pointer_pos()) {
                let t = self.span.time(pointer.x - time_left, time_w);
                if let Some(song) = self.song.as_ref() {
                    let bpb = song.loaded.song.beats_per_bar.max(1) as f64;
                    let bar = ((t as f64 * song.loaded.song.tempo / 60.0) / bpb).floor() as i64 + 1;
                    let mut next = drag.place.clone();
                    if drag.zone == 0 {
                        let delta = bar - drag.start_bar;
                        next.bar = (next.bar as i64 + delta).max(1) as u64;
                    } else if drag.zone == 1 {
                        let new_bar = bar.max(1) as u64;
                        if new_bar < next.bar + next.bars {
                            next.skip += new_bar.saturating_sub(next.bar);
                            next.bars = next.bars.saturating_sub(new_bar.saturating_sub(next.bar)).max(1);
                            next.bar = new_bar;
                        }
                    } else {
                        next.bars = (bar - next.bar as i64).max(1) as u64;
                    }
                    pending_clip = Some(ClipEdit {
                        removed: vec![drag.place],
                        added: vec![next],
                        restore: None,
                    });
                }
            }
            self.drag_from = None;
        }
        if response.clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                if pointer.x >= time_left {
                    let t = self.span.time(pointer.x - time_left, time_w).clamp(0.0, song_s);
                    self.engine
                        .controls
                        .seek((t * SAMPLE_RATE as f32) as u64);
                    let frame = (t * SAMPLE_RATE as f32) as u64;
                    self.selected_clip = song.clips.iter().position(|c| {
                        frame >= c.start_frame && frame < c.end_frame
                    });
                }
                if pointer.y >= lanes_top {
                    let lane = ((pointer.y - lanes_top) / lane_h).floor() as usize;
                    if lane < song.lane_ids.len() {
                        self.selected_lane = lane;
                    }
                }
            }
        }
        let _ = PEAK_HZ;
        if let Some((pattern, before, after)) = pending_note {
            self.apply_note_edit(&pattern, before, after);
        }
        if let Some(edit) = pending_clip {
            self.edit_clips(edit);
        }
    }

    fn draw_notes(&mut self, ui: &mut egui::Ui) {
        let Some(song) = self.song.as_ref() else {
            return;
        };
        let Some(ci) = self.selected_clip else {
            ui.label("Click a clip to edit its notes.");
            return;
        };
        let Some(clip) = song.clips.get(ci) else {
            return;
        };
        let Some(pi) = song.loaded.song.pattern_index(&clip.pattern) else {
            return;
        };
        let pattern = song.loaded.song.patterns[pi as usize].clone();
        ui.label(format!("Notes · {}", pattern.name));
        let mut pending: Option<(Note, Note)> = None;
        egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
            for note in &pattern.notes {
                ui.horizontal(|ui| {
                    ui.label(&note.at);
                    ui.label(note.pitch.clone().unwrap_or_else(|| "—".into()));
                    ui.label(format!("{:.2}", note.len));
                    if ui.button("+1").clicked() {
                        if let Some(p) = note.pitch.as_deref().and_then(retake_song::parse_pitch) {
                            let mut after = note.clone();
                            after.pitch = Some(format_pitch((p as i64 + 1).max(0) as u64, false));
                            after.hand = Some(true);
                            pending = Some((note.clone(), after));
                        }
                    }
                    if ui.button("off").clicked() {
                        let mut after = note.clone();
                        after.off = Some(true);
                        after.hand = Some(true);
                        pending = Some((note.clone(), after));
                    }
                });
            }
        });
        if let Some((before, after)) = pending {
            self.apply_note_edit(&pattern.name, before, after);
        }
    }

    fn draw_marks(&mut self, ui: &mut egui::Ui) {
        let empty = self.song.as_ref().map(|s| s.marks.is_empty()).unwrap_or(true);
        if empty {
            ui.label(egui::RichText::new("Select a moment, then hold Mark.").size(13.0).color(MUTED));
        }
        if !empty || !self.mark_words.is_empty() {
            ui.text_edit_multiline(&mut self.mark_words);
            if theme::text_button(ui, "Save mark", false).clicked() {
                self.make_mark();
            }
        }
        let marks = self
            .song
            .as_ref()
            .map(|s| s.marks.clone())
            .unwrap_or_default();
        let dir = self.song.as_ref().map(|s| s.dir.clone());
        for mark in marks {
            ui.group(|ui| {
                ui.label(format!("#{}  {}", mark.id, mark.state.word()));
                ui.label(&mark.words);
                if matches!(mark.state, MarkState::Draft) {
                    if ui.button("Send").clicked() {
                        if let Some(dir) = &dir {
                            match set_mark_state(dir, mark.id, MarkState::Working) {
                                Ok(_) => self.notice = format!("Mark {} sent", mark.id),
                                Err(err) => self.notice = err.message(),
                            }
                            if let Some(song) = self.song.as_mut() {
                                song.marks = list_marks(&song.dir).marks;
                            }
                        }
                    }
                }
                if let Some(q) = &mark.question {
                    ui.label(format!("Q: {q}"));
                    ui.text_edit_singleline(&mut self.mark_reply);
                    if ui.button("Send answer").clicked() {
                        if let Some(dir) = &dir {
                            if let Ok(mut live) = load_mark(dir, mark.id) {
                                live.reply = Some(self.mark_reply.trim().to_string());
                                let _ = save_mark(dir, &live);
                                if live.state == MarkState::Question {
                                    let _ = set_mark_state(dir, mark.id, MarkState::Working);
                                }
                                self.mark_reply.clear();
                                if let Some(song) = self.song.as_mut() {
                                    song.marks = list_marks(&song.dir).marks;
                                }
                            }
                        }
                    }
                }
                if let Some(summary) = &mark.summary {
                    ui.label(summary);
                }
                if ui.button("Undo mark").clicked() {
                    if let Some(dir) = &dir {
                        let _ = undo_mark(dir, mark.id);
                        if let Some(song) = self.song.as_mut() {
                            song.marks = list_marks(&song.dir).marks;
                        }
                    }
                }
            });
        }
        ui.separator();
        ui.label("Takes");
        let takes = self
            .song
            .as_ref()
            .map(|s| s.takes.clone())
            .unwrap_or_default();
        for take in takes {
            ui.horizontal(|ui| {
                ui.label(format!("{}  {}", take.number, take.note));
                if ui.button("Restore").clicked() {
                    if let Some(song) = &self.song {
                        if restore_take(&song.dir, take.number).is_ok() {
                            self.reload();
                        }
                    }
                }
            });
        }
    }

    fn draw_rules(&mut self, ui: &mut egui::Ui) {
        let Some(song) = self.song.as_mut() else {
            ui.label("Rules load with the song.");
            return;
        };
        let mut dirty = false;
        for rule in &mut song.rules.rules {
            ui.horizontal(|ui| {
                dirty |= ui.checkbox(&mut rule.on, "").changed();
                ui.label(&rule.sentence);
            });
        }
        if ui.button("Add rule").clicked() {
            song.rules.rules.push(Rule {
                sentence: "Keep the mix clear.".into(),
                measurement: None,
                limit: None,
                on: true,
            });
            dirty = true;
        }
        if dirty {
            let _ = save_rules(&song.dir, &song.rules);
        }
        if ui.button("Reload rules").clicked() {
            if let Ok(rules) = load_rules(&song.dir) {
                song.rules = rules;
            }
        }
    }

    fn draw_code(&mut self, ui: &mut egui::Ui) {
        let Some(song) = &self.song else {
            ui.label("song.json loads with the song.");
            return;
        };
        let dir = song.dir.clone();
        ui.horizontal(|ui| {
            if ui.selectable_label(self.code_file == "song.json", "song.json").clicked() {
                self.code_file = "song.json".into();
                self.code_text = song.song_text.clone();
            }
            let folder = std::path::Path::new(&dir).join("instruments");
            if let Ok(names) = list_dir(&folder.to_string_lossy()) {
                for name in names {
                    if !name.ends_with(".rs") {
                        continue;
                    }
                    if ui.selectable_label(self.code_file == name, &name).clicked() {
                        self.code_file = name.clone();
                        let path = folder.join(&name);
                        self.code_text = read_file_text(&path.to_string_lossy()).unwrap_or_default();
                    }
                }
            }
        });
        ui.label(if self.code_file == "song.json" {
            song_path(&dir)
        } else {
            std::path::Path::new(&dir)
                .join("instruments")
                .join(&self.code_file)
                .to_string_lossy()
                .into_owned()
        });
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.monospace(&self.code_text);
        });
    }

    fn watch_files(&mut self) {
        if self.load_rx.is_some() || self.last_watch.elapsed() < Duration::from_millis(700) {
            return;
        }
        self.last_watch = Instant::now();
        let Some(song) = &self.song else {
            return;
        };
        let stamp = song_stamp(&song.dir);
        if self.watch_stamp != 0 && stamp != self.watch_stamp {
            self.reload();
        }
        self.watch_stamp = stamp;
    }

    fn lower_h(&self) -> f32 {
        let mut h = theme::LOWER_H;
        if self.master_open {
            h += 56.0;
        }
        if self.lane_open.is_some() {
            h += 112.0;
        }
        if self.rack_open {
            h += 168.0;
        }
        h
    }

    fn draw_mixer(&mut self, ui: &mut egui::Ui) {
        let body_h = ui.available_height();
        let lanes = self.song.as_ref().map(|s| s.lane_ids.len()).unwrap_or(1).max(1) as f32;
        self.row_h = ((body_h - LANES_TOP - self.lower_h()) / lanes)
            .floor()
            .clamp(32.0, 96.0);

        for (name, h) in [
            ("Sections", theme::SECTIONS_H),
            ("Bars", theme::BARS_H),
            ("Marks", theme::MARKS_H),
        ] {
            theme::row_label(ui, name, h);
        }
        ui.allocate_ui_with_layout(
            Vec2::new(MIXER_W, theme::MIX_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add_space(22.0);
                ui.label(egui::RichText::new("Mix").size(11.0).color(MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("+ Track").size(11.0).color(if self.track_menu {
                                TEXT
                            } else {
                                MUTED
                            }))
                            .fill(if self.track_menu { theme::TRACK } else { Color32::TRANSPARENT })
                            .stroke(Stroke::new(1.0, MUTED.gamma_multiply(0.35)))
                            .corner_radius(7.0)
                            .min_size(Vec2::new(80.0, 24.0)),
                        )
                        .clicked()
                    {
                        self.track_menu = !self.track_menu;
                    }
                });
            },
        );

        let Some(song) = self.song.as_ref() else {
            ui.label(egui::RichText::new("Loading").size(12.0).color(MUTED));
            return;
        };
        let names = song.lane_names.clone();
        let ids = song.lane_ids.clone();
        let mut open_lane = None;
        let mut mute = None;
        let mut solo = None;
        let mut arm = None;
        for (i, name) in names.iter().enumerate() {
            let open = self.lane_open == Some(i) || self.selected_lane == i;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(MIXER_W, self.row_h), Sense::click());
            let painter = ui.painter();
            painter.rect_filled(rect, 0.0, if open { FILL } else { PANEL });
            painter.rect_filled(
                Rect::from_min_size(rect.left_top(), Vec2::new(4.0, rect.height())),
                0.0,
                theme::lane_hue(i),
            );
            painter.text(
                Pos2::new(rect.left() + 10.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("{}", i + 1),
                egui::FontId::proportional(11.0),
                MUTED,
            );
            painter.text(
                Pos2::new(rect.left() + 26.0, rect.center().y - 6.0),
                egui::Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(13.0),
                TEXT,
            );
            let peak = self.engine.controls.lane_peak(i as u64).clamp(0.0, 1.0);
            if peak > 0.01 {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 26.0, rect.center().y + 8.0),
                        Vec2::new(theme::NAME_W * peak, 2.0),
                    ),
                    0.0,
                    theme::lane_hue(i),
                );
            }
            if response.clicked() {
                open_lane = Some(i);
            }
            let mute_on = self.engine.controls.get(i as u64, Control::Mute) >= 0.5;
            let solo_on = self.engine.controls.get(i as u64, Control::Solo) >= 0.5;
            let armed = self.armed == Some(i);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(
                Pos2::new(rect.right() - 86.0, rect.top()),
                rect.right_bottom(),
            )), |ui| {
                ui.horizontal_centered(|ui| {
                    if theme::letter_key(ui, "A", armed).clicked() {
                        arm = Some(i);
                    }
                    if theme::letter_key(ui, "M", mute_on).clicked() {
                        mute = Some(i);
                    }
                    if theme::letter_key(ui, "S", solo_on).clicked() {
                        solo = Some(i);
                    }
                });
            });
        }
        if let Some(i) = open_lane {
            self.selected_lane = i;
            self.lane_open = if self.lane_open == Some(i) { None } else { Some(i) };
        }
        if let Some(i) = mute {
            self.toggle_lane_flag(i, Control::Mute);
        }
        if let Some(i) = solo {
            self.toggle_lane_flag(i, Control::Solo);
        }
        if let Some(i) = arm {
            if self.armed == Some(i) {
                self.armed = None;
                self.engine.live_lane.store(NO_LANE, Ordering::Relaxed);
            } else {
                self.selected_lane = i;
                self.arm_selected();
            }
        }
        let _ = ids;
        ui.allocate_space(Vec2::new(MIXER_W, self.lower_h()));
    }

    fn toggle_lane_flag(&mut self, lane: usize, control: Control) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let Some(id) = song.lane_ids.get(lane).cloned() else {
            return;
        };
        let on = self.engine.controls.get(lane as u64, control) >= 0.5;
        let value = if on { 0.0 } else { 1.0 };
        self.engine.controls.set(lane as u64, control, value);
        song.mix.set_by_hand(&id, control, value);
        self.mix_dirty = true;
    }

    fn draw_lower(&mut self, ui: &mut egui::Ui) {
        let lufs = self.engine.controls.momentary_lufs();
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if theme::text_button(ui, "Master", self.master_open).clicked() {
                self.master_open = !self.master_open;
            }
            ui.label(
                egui::RichText::new(format!("{lufs:.1} LUFS"))
                    .size(12.0)
                    .color(MUTED),
            );
            if let Some(i) = self.lane_open {
                if let Some(name) = self.song.as_ref().and_then(|s| s.lane_names.get(i).cloned()) {
                    ui.label(egui::RichText::new(format!("{name} FX")).size(12.0).color(TEXT));
                }
            }
            if theme::text_button(ui, "Master FX", self.rack_open).clicked() {
                self.rack_open = !self.rack_open;
                self.engine.controls.monitor_rack(self.rack_open);
            }
        });
        if self.master_open {
            if let Some(song) = self.song.as_mut() {
                let controls = Arc::clone(&self.engine.controls);
                let mut dirty = false;
                let mut learn = None;
                ui.horizontal(|ui| {
                    for control in [Control::MasterLevel, Control::Ceiling, Control::MasterPump] {
                        dirty |= slider_row(
                            ui,
                            &controls,
                            &mut song.mix,
                            0,
                            "",
                            control,
                            self.midi_learn,
                            &mut learn,
                        );
                    }
                });
                if dirty {
                    self.mix_dirty = true;
                }
                if let Some(target) = learn {
                    self.learn_target = Some(target);
                }
            }
        }
        if let Some(i) = self.lane_open {
            if let Some(song) = self.song.as_mut() {
                if let Some(id) = song.lane_ids.get(i).cloned() {
                    let controls = Arc::clone(&self.engine.controls);
                    let mut dirty = false;
                    let mut learn = None;
                    ui.horizontal_wrapped(|ui| {
                        for control in LANE_FX {
                            if matches!(control, Control::Mute | Control::Solo) {
                                continue;
                            }
                            dirty |= slider_row(
                                ui,
                                &controls,
                                &mut song.mix,
                                i as u64,
                                &id,
                                control,
                                self.midi_learn,
                                &mut learn,
                            );
                        }
                    });
                    if dirty {
                        self.mix_dirty = true;
                    }
                    if let Some(target) = learn {
                        self.learn_target = Some(target);
                    }
                }
            }
        }
    }

    fn poll_shot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot_path.clone() else {
            return;
        };
        if self.song.is_none() {
            return;
        }
        self.shot_wait = self.shot_wait.saturating_add(1);
        if self.shot_wait == 16 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            match save_bmp(&path, &image) {
                Ok(()) => println!("shot {path}"),
                Err(err) => eprintln!("shot: {err}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.shot_path = None;
        } else if self.shot_wait > 240 {
            eprintln!("shot timed out");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.shot_path = None;
        }
    }

    fn draw_rack(&mut self, ui: &mut egui::Ui) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let controls = Arc::clone(&self.engine.controls);
        let mut dirty = false;
        let mut learn = None;
        ui.label("Master rack");
        for i in 0..CONTROL_COUNT {
            let control = control_at(i);
            if control.spec().scope != Scope::Master {
                continue;
            }
            dirty |= slider_row(
                ui,
                &controls,
                &mut song.mix,
                0,
                "",
                control,
                self.midi_learn,
                &mut learn,
            );
        }
        if dirty {
            self.mix_dirty = true;
        }
        if let Some(target) = learn {
            self.learn_target = Some(target);
        }
    }
}

fn slider_row(
    ui: &mut egui::Ui,
    controls: &retake_mixer::Controls,
    mix: &mut MixerState,
    lane: u64,
    lane_id: &str,
    control: Control,
    learn: bool,
    learn_target: &mut Option<(u64, Control)>,
) -> bool {
    let spec = control.spec();
    let mut value = controls.get(lane, control);
    ui.horizontal(|ui| {
        if learn && ui.small_button("CC").clicked() {
            *learn_target = Some((lane, control));
        }
        ui.label(&spec.title);
        let changed = if spec.kind == Kind::Toggle {
            let mut on = value >= 0.5;
            let clicked = ui.checkbox(&mut on, "").changed();
            if clicked {
                value = if on { 1.0 } else { 0.0 };
            }
            clicked
        } else {
            ui.add(egui::Slider::new(&mut value, spec.min..=spec.max).show_value(false))
                .changed()
        };
        ui.label(spec.format(value));
        if changed {
            controls.set(lane, control, value);
            mix.set_by_hand(lane_id, control, value);
        }
        changed
    })
    .inner
}

fn clip_title(pattern: &str, lane_name: &str) -> String {
    let prefix = format!("{} ", lane_name.to_lowercase());
    if pattern.to_lowercase().starts_with(&prefix) {
        pattern[prefix.len()..].to_string()
    } else {
        pattern.to_string()
    }
}

fn save_bmp(path: &str, image: &egui::ColorImage) -> std::io::Result<()> {
    let w = image.size[0] as u32;
    let h = image.size[1] as u32;
    let row = ((w * 3 + 3) / 4) * 4;
    let pixel_bytes = row * h;
    let mut out = Vec::with_capacity(54 + pixel_bytes as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + pixel_bytes).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&pixel_bytes.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h as usize).rev() {
        for x in 0..w as usize {
            let c = image.pixels[y * image.size[0] + x];
            out.push(c.b());
            out.push(c.g());
            out.push(c.r());
        }
        for _ in (w * 3)..row {
            out.push(0);
        }
    }
    fs::write(path, out)
}

#[allow(dead_code)]
fn _keep_mark_type(_: &Mark, _: Beats) {}
