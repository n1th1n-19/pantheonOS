use std::io::Write;

mod run;
use run::run as eos_run;
use std::process::ExitCode;

const USAGE: &str =
    "usage: eos still OUT.ppm [WIDTH HEIGHT]   write the first frame (the bootloader logo)
       eos frame T OUT.ppm [WIDTH HEIGHT] write the frame at T seconds
       eos run                            show the splash under the running Wayland compositor";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let size = |rest: &[&str]| match rest {
        [w, h] => w.parse().ok().zip(h.parse().ok()),
        [] => Some((1080, 2408)),
        _ => None,
    };
    let res = match a.as_slice() {
        ["still", out, rest @ ..] => size(rest).map(|(w, h)| ppm(out, w, h, 0.0)),
        ["frame", t, out, rest @ ..] => t
            .parse()
            .ok()
            .zip(size(rest))
            .map(|(t, (w, h))| ppm(out, w, h, t)),
        ["run"] => Some(eos_run()),
        _ => None,
    };
    match res {
        Some(Ok(())) => ExitCode::SUCCESS,
        Some(Err(e)) => {
            eprintln!("eos: {e}");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn ppm(out: &str, w: usize, h: usize, t: f32) -> Result<(), String> {
    let l = eos::Layout::new(w, h);
    let mut buf = vec![eos::BG; w * h];
    eos::draw(&l, t, &mut buf, w);
    let mut f =
        std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?);
    write!(f, "P6\n{w} {h}\n255\n").map_err(|e| e.to_string())?;
    for p in buf {
        f.write_all(&[(p >> 16) as u8, (p >> 8) as u8, p as u8])
            .map_err(|e| e.to_string())?;
    }
    f.flush().map_err(|e| e.to_string())
}
