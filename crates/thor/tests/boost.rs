use std::fs;
use std::time::{Duration, Instant};

use thor::{Boost, Config, find_device};

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("thor-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn config_names_the_device_the_hold_and_each_knob() {
    let c = Config::parse(
        "# comment\nDEVICE=sec_touchscreen\nHOLD_MS=300\n\nBOOST=/sys/a 1300000\nBOOST=/sys/b 598000\n",
    )
    .unwrap();
    assert_eq!(c.device, "sec_touchscreen");
    assert_eq!(c.hold, Duration::from_millis(300));
    assert_eq!(
        c.knobs,
        vec![
            ("/sys/a".into(), "1300000".into()),
            ("/sys/b".into(), "598000".into())
        ]
    );
}

#[test]
fn hold_defaults_to_half_a_second() {
    let c = Config::parse("DEVICE=x\nBOOST=/sys/a 1\n").unwrap();
    assert_eq!(c.hold, Duration::from_millis(500));
}

#[test]
fn config_without_device_or_knobs_is_refused() {
    assert!(Config::parse("BOOST=/sys/a 1\n").is_err());
    assert!(Config::parse("DEVICE=x\n").is_err());
    assert!(
        Config::parse("DEVICE=x\nBOOST=/sys/a\n").is_err(),
        "a knob needs a value"
    );
    assert!(Config::parse("DEVICE=x\nHOLD_MS=soon\nBOOST=/sys/a 1\n").is_err());
}

#[test]
fn a_touch_raises_once_and_the_boost_ends_a_hold_after_the_last_touch() {
    let t0 = Instant::now();
    let ms = |n| t0 + Duration::from_millis(n);
    let mut b = Boost::new(Duration::from_millis(500));
    assert!(b.touch(ms(0)), "first touch raises");
    assert!(!b.touch(ms(100)), "already raised");
    assert_eq!(b.wait(ms(100)), Some(Duration::from_millis(500)));
    assert!(
        !b.expire(ms(599)),
        "still within the hold of the last touch"
    );
    assert!(b.expire(ms(600)), "lowered");
    assert_eq!(b.wait(ms(600)), None, "nothing to wait for");
    assert!(b.touch(ms(700)), "raises again");
}

#[test]
fn raise_writes_the_boost_and_lower_puts_back_what_was_there() {
    let d = dir("knobs");
    let (a, g) = (d.join("min_freq"), d.join("gpu_lock"));
    fs::write(&a, "130000\n").unwrap();
    fs::write(&g, "-1\n").unwrap();
    let conf = format!(
        "DEVICE=x\nBOOST={} 1300000\nBOOST={} 598000\n",
        a.display(),
        g.display()
    );
    let mut c = Config::parse(&conf).unwrap();
    c.raise().unwrap();
    assert_eq!(fs::read_to_string(&a).unwrap(), "1300000");
    assert_eq!(fs::read_to_string(&g).unwrap(), "598000");
    c.lower().unwrap();
    assert_eq!(fs::read_to_string(&a).unwrap(), "130000");
    assert_eq!(fs::read_to_string(&g).unwrap(), "-1");
}

#[test]
fn lower_before_raise_writes_nothing() {
    let d = dir("unraised");
    let a = d.join("min_freq");
    fs::write(&a, "130000\n").unwrap();
    let mut c = Config::parse(&format!("DEVICE=x\nBOOST={} 9\n", a.display())).unwrap();
    c.lower().unwrap();
    assert_eq!(fs::read_to_string(&a).unwrap(), "130000\n");
}

#[test]
fn the_touchscreen_is_found_by_its_name() {
    let d = dir("input");
    for (ev, name) in [("event4", "gpio-keys"), ("event5", "sec_touchscreen")] {
        fs::create_dir_all(d.join(ev).join("device")).unwrap();
        fs::write(d.join(ev).join("device/name"), format!("{name}\n")).unwrap();
    }
    assert_eq!(
        find_device(&d, "sec_touchscreen"),
        Some("/dev/input/event5".into())
    );
    assert_eq!(find_device(&d, "nothing"), None);
}
