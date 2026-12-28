//! Retake studio window.

mod audio;
mod ffi;
mod load;
mod midi;
mod settings;
mod synth;
mod theme;
mod ui;
mod view_model;

use std::env;
use std::process;
use std::sync::Arc;

use retake_mixer::Controls;

use crate::audio::EngineHandle;
use crate::load::resolve_song_dir;
use crate::midi::MidiInput;
use crate::ui::StudioApp;

struct Options {
    dir: Option<String>,
    width: f32,
    height: f32,
    probe: u64,
    shot: Option<String>,
}

fn parse_options(args: &[String]) -> Options {
    let mut o = Options {
        dir: None,
        width: 1440.0,
        height: 900.0,
        probe: 0,
        shot: None,
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--size" && i + 1 < args.len() {
            i += 1;
            let parts: Vec<&str> = args[i].split('x').collect();
            if parts.len() == 2 {
                o.width = parts[0].parse().unwrap_or(1440.0);
                o.height = parts[1].parse().unwrap_or(900.0);
            }
        } else if a == "--help" || a == "-h" {
            println!("usage: retake-app [SONG_DIR] [--size WxH] [--probe SECONDS] [--shot PNG]");
            process::exit(0);
        } else if a == "--probe" && i + 1 < args.len() {
            i += 1;
            o.probe = args[i].parse().unwrap_or(0);
        } else if a == "--shot" && i + 1 < args.len() {
            i += 1;
            o.shot = Some(args[i].clone());
        } else if !a.starts_with('-') && o.dir.is_none() {
            o.dir = Some(a.clone());
        }
        i += 1;
    }
    o
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let options = parse_options(&args);
    let song_dir = match resolve_song_dir(options.dir.as_deref()) {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("{err}");
            process::exit(2);
        }
    };

    let settings = crate::settings::load_settings();
    let midi_ok = MidiInput::open();
    if midi_ok && !settings.midi_device.is_empty() {
        crate::midi::MidiInput::set_source(&settings.midi_device);
    }
    let controls = Arc::new(Controls::new());
    let engine = EngineHandle::start(controls, &settings.audio_device, settings.buffer_frames);
    engine
        .monitor
        .store(settings.midi_monitor, std::sync::atomic::Ordering::Relaxed);

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([options.width, options.height])
            .with_min_inner_size([860.0, 600.0])
            .with_title("Retake"),
        ..Default::default()
    };

    let probe = options.probe;
    let shot = options.shot;
    let result = eframe::run_native(
        "Retake",
        native_options,
        Box::new(move |cc| {
            crate::theme::apply(&cc.egui_ctx);
            Ok(Box::new(StudioApp::new(song_dir, engine, midi_ok, probe, shot)))
        }),
    );

    MidiInput::close();
    if let Err(err) = result {
        eprintln!("{err}");
        process::exit(1);
    }
}
