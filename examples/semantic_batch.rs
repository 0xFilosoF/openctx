//! Measure repeated packets against one immutable workspace in the offline model job.

use {
    openctx::Workspace,
    serde_json::{Value, json},
    std::{env, io, path::PathBuf, time::Instant},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("Supply the semantic fixture directory")?,
    );
    let workspace = Workspace::open(&path)?;
    for line in io::stdin().lines() {
        let request = line?;
        let start = Instant::now();
        let packet = workspace.pack(&request)?;
        let micros = start.elapsed().as_micros();
        let response: Value = serde_json::from_str(&packet)?;
        if workspace.pack(&request)? != packet {
            return Err("The same snapshot and request produced different bytes".into());
        }
        println!(
            "{}",
            json!({"micros":micros,"bytes":packet.len(),"packet":response})
        );
    }
    Ok(())
}
