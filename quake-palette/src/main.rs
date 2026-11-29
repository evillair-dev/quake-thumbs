//! Extract the Quake 2 palette used for WAL thumbnails.
//!
//!     quake-palette <pak0.pak | colormap.pcx> [output.bin]
//!
//! With one argument (for example when you drag a file onto the exe) the
//! palette is written to `q2_palette.bin` next to this program, which is where
//! the thumbnail DLL looks for it.

use std::io::Read;
use std::path::PathBuf;
use std::{env, fs, process};

/// A very large pak0.pak is still well under this.
const MAX_INPUT_BYTES: u64 = 1024 * 1024 * 1024;

fn run(input: &str, output: &PathBuf) -> Result<(), String> {
    let meta = fs::metadata(input).map_err(|e| format!("cannot read {input}: {e}"))?;
    if meta.len() > MAX_INPUT_BYTES {
        return Err(format!("{input} is too large to be a Quake 2 pak or PCX"));
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    fs::File::open(input)
        .and_then(|mut f| f.read_to_end(&mut data))
        .map_err(|e| format!("cannot read {input}: {e}"))?;

    let palette = quake_formats::q2_palette_from_file(&data).map_err(|e| match e {
        quake_formats::DecodeError::NotFound => {
            format!("{input} is a PAK but has no pics/colormap.pcx (is it Quake 2's pak0.pak?)")
        }
        other => format!("could not read a palette from {input}: {other}"),
    })?;
    fs::write(output, palette.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", output.display()))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 {
        eprintln!("usage: quake-palette <pak0.pak | colormap.pcx> [output.bin]");
        eprintln!("With one argument the palette is saved as q2_palette.bin next to this program.");
        process::exit(2);
    }
    let drag_and_drop = args.len() == 1;
    let output = match args.get(1) {
        Some(p) => PathBuf::from(p),
        None => env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|d| d.join("q2_palette.bin")))
            .unwrap_or_else(|| PathBuf::from("q2_palette.bin")),
    };

    let result = run(&args[0], &output);
    match &result {
        Ok(()) => println!("Saved Quake 2 palette to {}", output.display()),
        Err(e) => eprintln!("Error: {e}"),
    }
    if drag_and_drop {
        println!("Press Enter to close.");
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
    }
    process::exit(if result.is_ok() { 0 } else { 1 });
}
