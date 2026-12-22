use std::io::Write;
use std::process::ExitCode;

mod run;

const USAGE: &str = "usage: ra still OUT.ppm [WIDTH HEIGHT] [SURFACE.jsonl]   write the screen
       ra run [SURFACE.jsonl]                            show Ra under the running Wayland compositor

SURFACE.jsonl is an A2UI v0.9 stream, one message a line; Ra shows the surface created last.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    // [WIDTH HEIGHT] [SURFACE]
    let size = |rest: &[&str]| -> Option<(usize, usize, Option<String>)> {
        match rest {
            [w, h, f @ ..] if f.len() <= 1 && w.parse::<usize>().is_ok() => Some((
                w.parse().ok()?,
                h.parse().ok()?,
                f.first().map(|f| f.to_string()),
            )),
            [f] => Some((1080, 2408, Some(f.to_string()))),
            [] => Some((1080, 2408, None)),
            _ => None,
        }
    };
    let res = match a.as_slice() {
        ["still", out, rest @ ..] => size(rest).map(|(w, h, f)| ppm(out, w, h, f.as_deref())),
        ["run"] => Some(run::run(None)),
        ["run", f] => Some(run::run(Some(f))),
        _ => None,
    };
    match res {
        Some(Ok(())) => ExitCode::SUCCESS,
        Some(Err(e)) => {
            eprintln!("ra: {e}");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn ppm(out: &str, w: usize, h: usize, surface: Option<&str>) -> Result<(), String> {
    let (surfaces, shown) = run::open(surface)?;
    let view = shown
        .and_then(|id| surfaces.get(&id))
        .map(a2ui::Surface::view)
        .unwrap_or_default();
    let frame = ra::still_with(w, h, &run::clock(), &view);
    let mut f =
        std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?);
    write!(f, "P6\n{w} {h}\n255\n").map_err(|e| e.to_string())?;
    for p in frame {
        f.write_all(&[(p.0 >> 16) as u8, (p.0 >> 8) as u8, p.0 as u8])
            .map_err(|e| e.to_string())?;
    }
    f.flush().map_err(|e| e.to_string())
}
