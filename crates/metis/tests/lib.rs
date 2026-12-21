use metis::{Run, best_threads, conf, parse_bench};

// two configurations as llama-bench -o json prints them (fields trimmed)
const BENCH: &str = r#"[
  {"n_threads": 6, "n_prompt": 128, "n_gen": 0, "avg_ts": 45.7},
  {"n_threads": 6, "n_prompt": 0, "n_gen": 64, "avg_ts": 12.3},
  {"n_threads": 7, "n_prompt": 128, "n_gen": 0, "avg_ts": 51.0},
  {"n_threads": 7, "n_prompt": 0, "n_gen": 64, "avg_ts": 12.5}
]"#;

fn run(threads: u32, prompt: f64, generate: f64) -> Run {
    Run {
        threads,
        prompt,
        generate,
    }
}

#[test]
fn pairs_prompt_and_generation_speeds_by_thread_count() {
    assert_eq!(
        parse_bench(BENCH).unwrap(),
        vec![run(6, 45.7, 12.3), run(7, 51.0, 12.5)]
    );
    assert!(parse_bench("not json").is_err());
}

#[test]
fn picks_the_fastest_generation() {
    // measured on the F13 with Thoth listening: 8 threads lose a quarter of the speed
    let runs = [
        run(4, 32.4, 10.3),
        run(6, 45.7, 12.3),
        run(7, 51.0, 12.5),
        run(8, 45.7, 9.4),
    ];
    assert_eq!(best_threads(&runs), Some(7));
}

#[test]
fn within_three_percent_the_faster_prompt_wins() {
    let runs = [run(6, 45.0, 12.6), run(7, 51.0, 12.4)];
    assert_eq!(best_threads(&runs), Some(7));
    let runs = [run(6, 45.0, 13.0), run(7, 51.0, 12.4)];
    assert_eq!(best_threads(&runs), Some(6));
    assert_eq!(best_threads(&[]), None);
}

#[test]
fn writes_athena_conf_with_the_measurements_as_comments() {
    let c = conf(7, &[run(6, 45.7, 12.3), run(7, 51.0, 12.5)], "qwen3.5-0.8b");
    assert!(c.lines().any(|l| l == "THREADS=7"), "{c}");
    assert!(c.contains("# metis: qwen3.5-0.8b"));
    assert!(c.contains("#  7 threads: prompt 51.0, generation 12.5 tokens/s"));
}
