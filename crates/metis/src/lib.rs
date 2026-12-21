//! Metis, PantheonOS's per-phone tuning: reads llama-bench results and picks the thread count
//! Athena should use on this phone, under the load the phone really runs (Thoth listening).

use serde::Deserialize;
use std::collections::BTreeMap;

/// Speeds in tokens per second for one thread count.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub threads: u32,
    pub prompt: f64,
    pub generate: f64,
}

#[derive(Deserialize)]
struct BenchRow {
    n_threads: u32,
    n_prompt: u32,
    n_gen: u32,
    avg_ts: f64,
}

/// Results of `llama-bench -o json`, one prompt and one generation test per thread count.
pub fn parse_bench(json: &str) -> Result<Vec<Run>, serde_json::Error> {
    let rows: Vec<BenchRow> = serde_json::from_str(json)?;
    let mut by_threads: BTreeMap<u32, Run> = BTreeMap::new();
    for r in rows {
        let run = by_threads.entry(r.n_threads).or_insert(Run {
            threads: r.n_threads,
            prompt: 0.0,
            generate: 0.0,
        });
        if r.n_gen > 0 {
            run.generate = r.avg_ts;
        } else if r.n_prompt > 0 {
            run.prompt = r.avg_ts;
        }
    }
    Ok(by_threads.into_values().collect())
}

/// The thread count with the fastest generation, which is what a person waits for. Runs within
/// 3% of it are as good within measurement noise; of those, the fastest prompt reading wins.
pub fn best_threads(runs: &[Run]) -> Option<u32> {
    let top = runs.iter().map(|r| r.generate).fold(f64::MIN, f64::max);
    runs.iter()
        .filter(|r| r.generate >= top * 0.97)
        .max_by(|a, b| a.prompt.total_cmp(&b.prompt))
        .map(|r| r.threads)
}

/// `/etc/pantheon/athena.conf`, read by pantheon-athena.service.
pub fn conf(threads: u32, runs: &[Run], model: &str) -> String {
    let mut c = format!("# metis: {model}, tokens per second by thread count\n");
    for r in runs {
        c += &format!(
            "# {:>2} threads: prompt {:.1}, generation {:.1} tokens/s\n",
            r.threads, r.prompt, r.generate
        );
    }
    c + &format!("THREADS={threads}\n")
}
