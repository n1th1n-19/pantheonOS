use std::process::Command;

fn hermes(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hermes"))
        .args(args)
        .output()
        .expect("hermes runs")
}

#[test]
fn new_token_prints_a_fresh_random_token() {
    let a = String::from_utf8(hermes(&["new-token"]).stdout).unwrap();
    let b = String::from_utf8(hermes(&["new-token"]).stdout).unwrap();
    assert_eq!(a.trim().len(), 64, "{a}");
    assert!(a.trim().chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
}

#[test]
fn unknown_commands_print_usage() {
    let o = hermes(&["nope"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("hermes serve"));
}
