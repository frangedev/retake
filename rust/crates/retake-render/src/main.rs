use std::env;
use std::process;
use std::time::Instant;

use retake_cli::build::{build_song, run_render};
use retake_cli::paths::tool_root;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: retake-render <song folder> <output folder>");
        process::exit(2);
    }
    let start = Instant::now();
    let root = match tool_root() {
        Ok(root) => root,
        Err(err) => {
            eprintln!("{}", err.what);
            process::exit(1);
        }
    };
    match build_song(&root, &args[0]).and_then(|built| run_render(&built, &args[0], &args[1])) {
        Ok(()) => {
            eprintln!("rendered in {} ms", start.elapsed().as_millis());
        }
        Err(err) => {
            eprintln!("{}", err.what);
            process::exit(1);
        }
    }
}
