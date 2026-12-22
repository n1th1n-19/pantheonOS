use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use thor::{Boost, Config, find_device};

const USAGE: &str = "usage: thor boost [CONF]   (default /etc/pantheon/touch-boost.conf)";

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let conf = match args.as_slice() {
        [cmd] if cmd == "boost" => "/etc/pantheon/touch-boost.conf",
        [cmd, conf] if cmd == "boost" => conf.as_str(),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(e) = boost(conf) {
        eprintln!("thor: {e}");
        std::process::exit(1);
    }
}

fn boost(conf: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(conf).map_err(|e| format!("{conf}: {e}"))?;
    let mut config = Config::parse(&text).map_err(|e| format!("{conf}: {e}"))?;
    let node = find_device(Path::new("/sys/class/input"), &config.device)
        .ok_or_else(|| format!("no input device called {}", config.device))?;
    let mut dev = File::open(&node).map_err(|e| format!("{node}: {e}"))?;
    // SAFETY: plain signal handlers that only store to an atomic.
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
    }
    eprintln!("thor: touch boost on {node}");
    let mut boost = Boost::new(config.hold);
    let mut buf = [0u8; 4096];
    let result = loop {
        let timeout = boost.wait(Instant::now());
        let ms = timeout.map_or(-1, |d| d.as_millis().min(i32::MAX as u128 - 1) as i32 + 1);
        let mut pfd = libc::pollfd {
            fd: dev.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd for the length of the call.
        let ready = unsafe { libc::poll(&mut pfd, 1, ms) };
        if STOP.load(Ordering::Relaxed) {
            break Ok(());
        }
        if ready > 0 {
            // any event from the touchscreen counts: the boost does not need to know what it was
            match dev.read(&mut buf) {
                Ok(0) => break Err(format!("{node} closed")),
                Ok(_) => {
                    if boost.touch(Instant::now())
                        && let Err(e) = config.raise()
                    {
                        eprintln!("thor: raising clocks: {e}");
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => break Err(format!("{node}: {e}")),
            }
        } else if boost.expire(Instant::now())
            && let Err(e) = config.lower()
        {
            eprintln!("thor: lowering clocks: {e}");
        }
    };
    // never leave the clocks raised on the way out
    config
        .lower()
        .map_err(|e| format!("lowering clocks: {e}"))?;
    result
}
