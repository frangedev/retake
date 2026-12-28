# Retake

The original Retake is a code-first music studio. Your agent writes every song as a program. The notes, the instruments and even the singing voice are code, with no samples. You listen and mark a moment, your coding agent changes the song, and you hear the change while the song plays. `B` plays the version from before, `X` takes the change back.

This repository is that studio converted to Rust. The conversion is for testing the original design on a stable stack, and for faster builds, iteration, and day-to-day work. Songs keep their JSON data and live instrument code as `instruments/*.rs`. The programs that run are the Rust binaries. Native C audio and MIDI stay in place.

![Retake studio with How Low 60s](docs/img/studio.png)

## Build and run

You need a stable Rust toolchain and a C compiler. On Windows that is Visual Studio Build Tools with the C++ workload.

```sh
cd rust
cargo build --release --workspace
cargo run --release -p retake-cli -- open ../songs/how-low-60s
```

Or open the window directly:

```sh
cd rust
cargo run --release -p retake-app -- ../songs/how-low-60s
```

Useful commands, from `rust/`:

```sh
cargo test --workspace
cargo run -p retake-cli -- help
cargo run -p retake-cli -- prepare ../songs/how-low-60s kick kick /tmp/retake-prep 36 48
cargo run -p retake-render -- ../songs/how-low-60s /tmp/retake-how-low-60s
```

On Windows, `cargo run -p retake-cli -- open ..\songs\how-low-60s`.

The first open compiles the song instruments and renders the dry lanes. That takes some seconds. For a silent audio device, set `RETAKE_AUDIO=null`.

| System | You need |
|---|---|
| Windows 10 or 11, x86-64 | Git, Rust stable, Visual Studio Build Tools with the C++ workload |
| Linux, x86-64 or arm64 | Rust stable, a C compiler, ALSA/Pulse/PipeWire development packages as needed by miniaudio |
| macOS | Rust stable, Xcode Command Line Tools |

## What the tree contains

| Path | Contents |
|---|---|
| `rust/crates/retake-song` | Song JSON, marks, takes, edits, recording, tracks |
| `rust/crates/retake-engine` | Event plan, dry-lane render, live-key prepare |
| `rust/crates/retake-instruments` | Shared synths and builtins used by song crates |
| `rust/crates/retake-mixer` | Live mixer, inserts, mastering, WAV export |
| `rust/crates/retake-checks` | Loudness, peak, clipping, silence, reach |
| `rust/crates/retake-cli` | The `retake` command |
| `rust/crates/retake-app` | The studio window |
| `rust/crates/retake-render` | Headless dry-lane render |
| `app/*.c`, `app/vendor/miniaudio.h` | Native audio and MIDI |
| `songs/*/song.json`, `mixer.json`, `rules.json` | Song data |
| `songs/*/instruments/*.rs` | Live song instrument code, compiled on check and render |

Audio is 48 kHz stereo interleaved `f32`. Dry lanes render first, then the mixer. The audio callback stays in C and does not allocate, lock, or do I/O.

## Instruments

Nine instruments come with Retake, with more than 80 presets. Song folders call these shared Rust synths from their own `instruments/*.rs` files.

| Instrument | Sound |
|---|---|
| MOOGX D | After the Minimoog Model D: three oscillators into a transistor ladder filter. |
| PROPHET-X 5 | After the Prophet-5: hard sync, poly-mod and both filter revisions. |
| JUNO-X 60 | After the Juno-60: one oscillator per voice and the wide stereo chorus. |
| DXXX | After the DX7: six FM operators and all 32 algorithms. |
| HammondX B-3 | After the Hammond B-3: 91 tonewheels, nine drawbars and a rotary speaker. |
| FableSynth WT-1 | Two morphing wavetable oscillators with ten warp modes. |
| CHOIRX | A solo singer or a full choir, from a model of the throat and mouth. |
| STRATA | Clouds of tiny grains, cut from textures that the code computes. |
| DRUMX | Kick, snare, clap, toms, hats and cymbals, modeled as skins and metal plates. |

Bundled songs:

- `songs/how-low-60s` — 35 bars, 140 BPM
- `tests/how-low` — the short test song
- `songs/nodetool-showcase`
- `songs/fablesynth-showcase`

Edit a song by changing `song.json` and `instruments/*.rs`. The next check or render rebuilds that song crate.

## Studio window

- Space plays or pauses. Home returns to the start. Arrow keys move by a beat, Shift+arrow by a bar.
- Drag on the timeline to select a moment. Hold `M` or **Hold to mark** for 1.5 seconds to save a mark. **Send** puts the mark in work for the agent.
- `L` toggles loop. `R` records MIDI on the armed lane. `B` switches to the previous take when that cache exists.
- `G` / `H` zoom, `Z` fits the song. Ctrl+wheel zooms.
- Ctrl+C / X / V / D / T copy, cut, paste, duplicate and split the selected clip. Drag a clip to move it, or drag an edge to trim it. Drag a note to change time or pitch.
- Mixer, Master FX, Marks, Rules and Code are in the window. Export writes `export.wav` in the song folder.
- MIDI Learn maps a CC onto a mixer control. Settings store audio device, buffer, MIDI device, channel, monitor and mappings in `~/.config/retake/settings.json`.
- The window reloads when `song.json`, mixer, rules, marks or `instruments/*.rs` change on disk.
- `--probe SECONDS` plays the song, prints audio figures, then closes. `--shot FILE` writes a window screenshot.

## CLI

`retake open`, `next`, `scope`, `check`, `offer`, `ask`, `stuck`, `propose`, `trust`, `hand`, `prepare`, `help`.

`next`, `scope`, `check`, `offer`, `ask`, `stuck` and `propose` take `--song SONG`. Without it they use the current folder, else the last song used.

A song folder holds `instruments/*.rs`. The CLI compiles those files into a song render program. Trust an extra song with `retake trust SONG`. How Low 60s is trusted by path.

## Known differences from the original studio

The Rust conversion is playable and tested. The window is egui.

- Native macOS menus and pinch gestures are not ported.
- Original Python end-to-end scripts still describe the previous tree. The Rust workspace has its own tests.
- Check fingerprints are Rust-side.
- Bit-identical audio against the original is not a requirement. Compare peaks, loudness, timing and listening.

## Trust

Retake renders the example song and the songs you trust with `retake trust SONG`. An untrusted song with a finished render opens for playback only.

## Limits

- Takes are measured, not heard.
- The whole song renders after each change.
- There is no rules measurement yet.

## License

MIT, see [LICENSE](LICENSE). Two parts have their own license: miniaudio (`app/vendor/miniaudio-LICENSE.txt`) and the fonts of the page (`docs/fonts/OFL.txt`).
