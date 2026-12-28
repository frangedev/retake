//! retake: direct a song by listening.

use std::env;
use std::process;

use retake_cli::check::check_command;
use retake_cli::finish::{ask_command, offer_command, propose_command, stuck_command};
use retake_cli::hand::hand_command;
use retake_cli::next::next_command;
use retake_cli::open::open_command;
use retake_cli::paths::{add_trust, canonical, find_song};
use retake_cli::prepare::prepare_command;
use retake_cli::scope::scope_command;
use retake_cli::text::{clean, line, say, stop, Stop};

const HELP: &str = "retake: direct a song by listening. SONG is a song folder.
  retake open SONG                 build if needed and open the window
  retake next [--timeout SECONDS]  wait for a mark and print it as JSON
  retake scope MARK moment|sound TEXT   say how you understood the mark
  retake check                     build, render and check your edit
  retake offer MARK --summary TEXT make the checked take live; the window plays it at once
  retake ask MARK TEXT [--answer TEXT]...   put a question on the mark card
  retake stuck MARK TEXT           give up on a mark; the song is put back
  retake propose LANE CONTROL VALUE   suggest a mixer value (LANE may be master)
  retake trust SONG                trust the code in a song folder (ask the user)
  retake hand SONG EDIT-FILE       for the window: apply the person's note edits as a new take
  retake prepare SONG LANE SOUND OUT [KEY...]  prepare live MIDI notes of a sound
  retake help
next, scope, check, offer, ask, stuck and propose take --song SONG. Without it they use the
current folder, else the last song used.";

struct Args {
    words: Vec<String>,
    song: Option<String>,
    summary: Option<String>,
    answers: Vec<String>,
    timeout: u64,
}

fn parse(args: &[String]) -> Result<Args, Stop> {
    let mut out = Args {
        words: Vec::new(),
        song: None,
        summary: None,
        answers: Vec::new(),
        timeout: 0,
    };
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].clone();
        if a == "--song" || a == "--summary" || a == "--answer" || a == "--timeout" {
            if i + 1 >= args.len() {
                return Err(stop(format!("{a} needs a value; see retake help")));
            }
            let v = args[i + 1].clone();
            if a == "--song" {
                out.song = Some(v);
            } else if a == "--summary" {
                out.summary = Some(v);
            } else if a == "--answer" {
                out.answers.push(v);
            } else {
                out.timeout = v
                    .parse::<u64>()
                    .map_err(|_| stop("--timeout takes whole seconds"))?;
            }
            i += 2;
        } else if a.starts_with("--") {
            return Err(stop(format!("unknown option {}; see retake help", line(&a))));
        } else {
            out.words.push(a);
            i += 1;
        }
    }
    Ok(out)
}

fn mark_number(text: &str) -> Result<u64, Stop> {
    text.parse::<u64>().map_err(|_| {
        stop(format!(
            "MARK is a number, such as 1, not \"{}\"",
            line(text)
        ))
    })
}

fn run(args: &[String]) -> Result<u8, Stop> {
    let a = parse(args)?;
    if a.words.is_empty() || a.words[0] == "help" {
        say(HELP);
        return Ok(0);
    }
    let verb = a.words[0].clone();
    let n = a.words.len() - 1;
    let usage = format!("wrong arguments for {}; see retake help", line(&verb));
    if verb == "open" || verb == "trust" {
        let dir = if n == 1 {
            Some(a.words[1].clone())
        } else if n == 0 {
            a.song.clone()
        } else {
            None
        };
        let Some(folder) = dir else {
            return Err(stop(format!("say which song folder: retake {verb} SONG")));
        };
        let song = canonical(&folder)?;
        if verb == "open" {
            return open_command(&song);
        }
        add_trust(&song)?;
        say(&format!(
            "Trusted: {song}. Its instrument code may now be built and run on this computer."
        ));
        return Ok(0);
    }
    if verb == "hand" {
        if n != 2 {
            return Err(stop(usage));
        }
        hand_command(&canonical(&a.words[1])?, &a.words[2])?;
        return Ok(0);
    }
    if verb == "prepare" {
        if n < 4 {
            return Err(stop(usage));
        }
        let keys: Vec<String> = a.words[5..].to_vec();
        prepare_command(
            &canonical(&a.words[1])?,
            &a.words[2],
            &a.words[3],
            &a.words[4],
            &keys,
        )?;
        return Ok(0);
    }
    let known = ["next", "scope", "check", "offer", "ask", "stuck", "propose"];
    if !known.contains(&verb.as_str()) {
        return Err(stop(format!(
            "unknown command {}; see retake help",
            line(&verb)
        )));
    }
    let song = find_song(a.song.as_deref())?;
    if verb == "next" {
        if n != 0 {
            return Err(stop(usage));
        }
        return next_command(&song, a.timeout);
    }
    if verb == "check" {
        if n != 0 {
            return Err(stop(usage));
        }
        return check_command(&song);
    }
    if verb == "scope" {
        if n != 3 {
            return Err(stop(usage));
        }
        scope_command(&song, mark_number(&a.words[1])?, &a.words[2], &a.words[3])?;
    } else if verb == "offer" {
        if n != 1 {
            return Err(stop(usage));
        }
        let Some(summary) = a.summary.clone() else {
            return Err(stop("add --summary \"what changed\""));
        };
        offer_command(&song, mark_number(&a.words[1])?, &summary)?;
    } else if verb == "ask" {
        if n != 2 {
            return Err(stop(usage));
        }
        ask_command(&song, mark_number(&a.words[1])?, &a.words[2], &a.answers)?;
    } else if verb == "stuck" {
        if n != 2 {
            return Err(stop(usage));
        }
        stuck_command(&song, mark_number(&a.words[1])?, &a.words[2])?;
    } else {
        if n != 3 {
            return Err(stop(usage));
        }
        propose_command(&song, &a.words[1], &a.words[2], &a.words[3])?;
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => process::exit(code as i32),
        Err(Stop { what }) => {
            eprintln!("retake: {}", clean(&what));
            process::exit(1);
        }
    }
}
