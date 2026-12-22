//! Run with cargo bench --locked --bench retrieval on a quiet machine.
use {
    openctx::Workspace,
    serde_json::{Value, json},
    std::{fmt::Write, fs, hint::black_box, path::Path, process::Command, time::Instant},
};

const TASK: &str =
    "delivery journal refund audit revoke ledger snapshot status shipment attempt receipt budget";
const CLOCK: &str = "2026-12-01T00:00:00Z";
const N: usize = 1000;
const RUNS: usize = 30;
fn generate(root: &Path) {
    fs::create_dir(root.join("knowledge")).unwrap();
    fs::write(
        root.join("openctx.toml"),
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n",
    )
    .unwrap();
    let terms = TASK.split(' ').collect::<Vec<_>>();
    for i in 0..N {
        let mut text = format!(
            "---\ntype: Rule\ntitle: Processing batch {i}\nx-openctx-paths: [services/batch{i}/**]\n---\n# Procedure\n\n"
        );
        for j in 1..=5 {
            let target = (i + j) % N;
            write!(text, "[Related {target}](rule-{target:04}.md) ").unwrap();
        }
        let mut n = 0;
        while text.len() < 4096 {
            let term = terms[(i + n * 3) % terms.len()];
            write!(text,"\n\nReview the {term} process for batch {i} before closing step {n}. Record each decision with a timestamp and cite the source for any correction.").unwrap();
            n += 1;
        }
        text.truncate(4095);
        text.push('\n');
        fs::write(root.join(format!("knowledge/rule-{i:04}.md")), text).unwrap();
    }
}
fn measure(mut query: impl FnMut() -> String, expected: &str) -> Value {
    let mut micros = Vec::new();
    for _ in 0..RUNS {
        let start = Instant::now();
        let data = black_box(query());
        micros.push(start.elapsed().as_micros() as u64);
        assert_eq!(data, expected);
    }
    micros.sort_unstable();
    json!({"median_us":(micros[14]+micros[15])/2,"p95_us":micros[28],"samples_us":micros})
}
fn main() {
    let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    generate(temp.path());
    let request =
        json!({"schema":"request.v1","task":TASK,"as_of":CLOCK,"format":"json","max_bytes":16384})
            .to_string();
    let process = || {
        let run = Command::new(env!("CARGO_BIN_EXE_openctx"))
            .current_dir(temp.path())
            .args(["pack", "--task", TASK, "--as-of", CLOCK, "--format", "json"])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8(run.stdout).unwrap()
    };
    let expected = process();
    assert!(expected.len() <= 16384);
    let warm = measure(process, &expected);
    let ws = Workspace::open(temp.path()).unwrap();
    let indexed = measure(|| ws.pack(&request).unwrap(), &expected);
    let peak = fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines()
            .find(|line| line.starts_with("VmHWM:"))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
    });
    println!(
        "{}",
        json!({"warm":warm,"indexed":indexed,"limit_bytes":16384,"serialized_bytes":expected.len(),"concepts":N,"peak_index_kib":peak,"runs":RUNS})
    );
}
