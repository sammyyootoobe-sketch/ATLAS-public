//! atlas-bench — run the ATLAS test bench from the command line (used by the Autopilot).
//! Registers the model in ATLAS's database if needed, runs the 6-case suite against a
//! local OpenAI-compatible server, and prints the result as one line of JSON.
//!
//! atlas-bench --db D:\ATLAS\system\atlas.db --name "Qwen3.6-35B-A3B" --endpoint http://127.0.0.1:8092/v1
//!             --model-id qwen --vram 13.5 --size 21.5 --context 32768 --source "unsloth/..."
use atlas_core::models::ModelSpec;
use atlas_core::store::Store;
use std::path::PathBuf;

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn main() {
    let need = |n: &str| arg(n).unwrap_or_else(|| { eprintln!("missing {n}"); std::process::exit(2) });
    let db = PathBuf::from(need("--db"));
    let spec = ModelSpec {
        name: need("--name"),
        endpoint: need("--endpoint"),
        model_id: need("--model-id"),
        size_gb: arg("--size").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        vram_gb: arg("--vram").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        context: arg("--context").unwrap_or_default(),
        license: arg("--license").unwrap_or_else(|| "see Model Register".into()),
        provenance: arg("--source").unwrap_or_default(),
    };
    let store = Store::open(&db).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let id = match store.models().unwrap_or_default().into_iter().find(|m| m.spec.name == spec.name) {
        Some(m) => m.id,
        None => match store.add_model(&spec) {
            Ok(id) => { let _ = store.audit("autopilot", "model.registered", &format!("#{id} {} at {}", spec.name, spec.endpoint)); id }
            Err(e) => { eprintln!("{e}"); std::process::exit(1) }
        },
    };
    let run = store.create_eval_run(id).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    drop(store);
    atlas_core::eval::execute_run(&db, run, || atlas_core::models::probe_hardware().vram_used_mb);
    let store = Store::open(&db).expect("db");
    let r = store.eval_runs(Some(id)).ok().and_then(|v| v.into_iter().find(|x| x.id == run));
    match r {
        Some(r) => println!("{}", serde_json::json!({ "model": spec.name, "model_db_id": id, "run": r.id, "status": r.status,
            "passed": r.passed, "total": r.total, "avg_latency_ms": r.avg_latency_ms, "tokens_per_s": r.tokens_per_s,
            "vram_peak_mb": r.vram_peak_mb, "error": r.error,
            "failed_cases": r.results.iter().filter(|c| !c.passed).map(|c| c.case_id.clone()).collect::<Vec<_>>() })),
        None => { eprintln!("run not found"); std::process::exit(1) }
    }
}
