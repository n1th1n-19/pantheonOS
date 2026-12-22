use std::io::Write;
use std::process::ExitCode;

mod run;

const USAGE: &str = "usage: ra still OUT.ppm [WIDTH HEIGHT]   write the placeholder screen
       ra run                            show Ra under the running Wayland compositor";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let size = |rest: &[&str]| match rest {
        [w, h] => w.parse().ok().zip(h.parse().ok()),
        [] => Some((1080, 2408)),
        _ => None,
    };
    let res = match a.as_slice() {
        ["still", out, rest @ ..] => size(rest).map(|(w, h)| ppm(out, w, h)),
        ["run"] => Some(run::run()),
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

fn ppm(out: &str, w: usize, h: usize) -> Result<(), String> {
    let frame = ra::still(w, h, &run::clock());
    let mut f =
        std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?);
    write!(f, "P6\n{w} {h}\n255\n").map_err(|e| e.to_string())?;
    for p in frame {
        f.write_all(&[(p.0 >> 16) as u8, (p.0 >> 8) as u8, p.0 as u8])
            .map_err(|e| e.to_string())?;
    }
    f.flush().map_err(|e| e.to_string())
}
