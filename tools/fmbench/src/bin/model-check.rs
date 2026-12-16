// SPDX-License-Identifier: AGPL-3.0-or-later
//! Validate FM model files (`kind: "org.oscairn.fm/model"`, version 1) with the same reader the
//! plugin uses.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: model-check <file.json>...");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for arg in &args {
        match fm_clap::model::read(Path::new(arg)) {
            Ok(m) => println!("{arg}: ok, {} {:?}", m.id, m.name),
            Err(e) => {
                eprintln!("refused: {e}");
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
