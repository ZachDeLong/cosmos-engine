use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Catalog = BTreeMap<String, Record>;
type Hashes = BTreeMap<String, String>;
const LOCK: &str = "research/evidence.sha256.json";
const INDEX: &str = "research/CATALOG.md";
const LANE: &str = "baselines/phase2b-lanes.json";
const DIRS: [(&str, &str, &str); 3] = [
    ("EXP", "research/experiments", "Experiments"),
    ("ADR", "decisions", "Architecture decisions"),
    ("ASM", "research/assumptions", "Assumptions"),
];

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    title: String,
    date: String,
    status: String,
    summary: String,
    rationale: String,
    alternatives: String,
    limits: String,
    revisit: String,
    depends_on: Vec<String>,
    evidence: Vec<String>,
    commits: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    design: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reproduce: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runner: Option<String>,
}
fn read_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    serde_json::from_slice(&fs::read(path).map_err(|e| format!("{path} {e}"))?)
        .map_err(|e| format!("{path} {e}").into())
}
fn valid_id(id: &str, kind: &str) -> bool {
    id.strip_prefix(kind)
        .and_then(|s| s.strip_prefix('-'))
        .is_some_and(|s| s.len() == 3 && s != "000" && s.bytes().all(|b| b.is_ascii_digit()))
}
fn validate_record(r: &Record, kind: &str) -> Result<()> {
    let statuses = &match kind {
        "EXP" => &[
            "passed",
            "failed",
            "mixed",
            "observed",
            "planned",
            "in-progress",
        ][..],
        "ADR" => &[
            "accepted",
            "provisional",
            "deferred",
            "superseded",
            "rejected",
        ][..],
        _ => &["supported", "open", "limited", "refuted", "retired"][..],
    };
    if !valid_id(&r.id, kind) || !statuses.contains(&r.status.as_str()) {
        return Err(format!("{} invalid ID or status {}", r.id, r.status).into());
    }
    if [
        &r.title,
        &r.summary,
        &r.rationale,
        &r.alternatives,
        &r.limits,
        &r.revisit,
    ]
    .iter()
    .any(|s| s.trim().is_empty() || s.contains("TODO"))
        || !valid_date(&r.date)
    {
        return Err(format!("{} incomplete record", r.id).into());
    }
    if kind == "EXP" {
        if !matches!(
            r.design.as_deref(),
            Some("preregistered" | "post-hoc" | "exploratory" | "engineering" | "retrospective")
        ) || r.reproduce.as_ref().is_none_or(|s| s.trim().is_empty())
        {
            return Err(format!("{} needs design and reproduction instructions", r.id).into());
        }
        if r.design.as_deref() == Some("preregistered")
            && (!r.evidence.iter().any(|x| x.contains("protocol"))
                || (r.status != "planned" && r.commits.is_empty()))
        {
            return Err(format!(
                "{} needs protocol evidence and its commit before execution",
                r.id
            )
            .into());
        }
    } else if r.runner.is_some() || r.design.is_some() || r.reproduce.is_some() {
        return Err(format!("{} experiment-only fields", r.id).into());
    }
    if r.evidence.is_empty() && r.depends_on.is_empty() {
        return Err(format!("{} missing evidence or dependency", r.id).into());
    }
    if kind == "EXP" && r.evidence.is_empty() {
        return Err(format!("{} missing source evidence", r.id).into());
    }
    if r.runner.as_ref().is_some_and(|s| {
        !matches!(
            s.as_str(),
            "run" | "gpu" | "integrators" | "gpu-wh" | "lanes" | "lanes-f64" | "viewer"
        )
    }) {
        return Err(format!("{} invalid benchmark", r.id).into());
    }
    for sha in &r.commits {
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("invalid commit {sha}").into());
        }
    }
    Ok(())
}
fn valid_date(s: &str) -> bool {
    let parts: Vec<_> = s.split('-').collect();
    if parts.len() != 3
        || s.len() != 10
        || parts[0].len() != 4
        || parts[1].len() != 2
        || !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let y = parts[0].parse::<u32>().unwrap_or(0);
    let m = parts[1].parse::<usize>().unwrap_or_default();
    let d = parts[2].parse::<u32>().unwrap_or_default();
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    y > 0
        && m > 0
        && m <= 12
        && d > 0
        && d <= [
            0,
            31,
            28 + u32::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][m]
}
fn visit(
    id: &str,
    c: &Catalog,
    path: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
) -> Result<()> {
    if done.contains(id) {
        return Ok(());
    }
    if !path.insert(id.to_owned()) {
        return Err(format!("cycle at {id}").into());
    }
    let r = c
        .get(id)
        .ok_or_else(|| format!("unknown dependency {id} in {path:?}"))?;
    for d in &r.depends_on {
        visit(d, c, path, done)?;
    }
    path.remove(id);
    done.insert(id.to_owned());
    Ok(())
}
fn impact(id: &str, c: &Catalog) -> Result<BTreeSet<String>> {
    if !c.contains_key(id) {
        return Err(format!("unknown record {id}").into());
    }
    let mut hits = BTreeSet::from([id.to_owned()]);
    loop {
        let n = hits.len();
        for (k, r) in c {
            if r.depends_on.iter().any(|d| hits.contains(d)) {
                hits.insert(k.clone());
            }
        }
        if n == hits.len() {
            return Ok(hits);
        }
    }
}
fn load() -> Result<Catalog> {
    let mut c = Catalog::new();
    for (kind, dir, _) in DIRS {
        for item in fs::read_dir(dir)? {
            let file = item?.path();
            if file.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let r: Record = read_json(file.to_str().ok_or("non-UTF8 filename")?)?;
            validate_record(&r, kind)?;
            if file.file_stem().unwrap() != r.id.as_str() || c.insert(r.id.clone(), r).is_some() {
                return Err(format!("bad or duplicate record {}", file.display()).into());
            }
        }
    }
    let mut done = BTreeSet::new();
    for k in c.keys() {
        visit(k, &c, &mut BTreeSet::new(), &mut done)?;
    }
    Ok(c)
}
fn collect(p: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    if !p.components().all(|c| matches!(c, Component::Normal(_)))
        || p.to_string_lossy().contains('\\')
    {
        return Err(format!("use relative paths with forward slashes: {}", p.display()).into());
    }
    let meta = p
        .symlink_metadata()
        .map_err(|e| format!("{} {e}", p.display()))?;
    if meta.is_symlink()
        || !p
            .canonicalize()?
            .starts_with(env::current_dir()?.canonicalize()?)
    {
        return Err(format!("invalid evidence path {}", p.display()).into());
    }
    if meta.is_dir() {
        if !p.starts_with("research/archive") {
            return Err("only archived studies may cite an entire directory".into());
        }
        for e in fs::read_dir(p)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type()?.is_dir()
                && (name == "target" || name == "__pycache__" || name.starts_with("run-"))
            {
                continue;
            }
            let sub = p.join(name).to_string_lossy().replace('\\', "/");
            collect(Path::new(&sub), files)?;
        }
    } else if meta.is_file() {
        files.insert(p.to_string_lossy().into_owned());
    } else {
        return Err("expected evidence file".into());
    }
    Ok(())
}
fn hashes(c: &Catalog) -> Result<Hashes> {
    let mut files = BTreeSet::new();
    for r in c.values() {
        for p in &r.evidence {
            collect(Path::new(p), &mut files)?;
        }
    }
    let mut h = Hashes::new();
    for p in files {
        let data = fs::read(&p)?;
        let digest = if p.ends_with(".png")
            || p.ends_with(".npz")
            || p.ends_with(".spv")
            || data.contains(&0)
        {
            Sha256::digest(&data)
        } else {
            Sha256::digest(std::str::from_utf8(&data)?.replace("\r\n", "\n").as_bytes())
        };
        h.insert(p, format!("{digest:x}"));
    }
    Ok(h)
}
fn compare_hashes(old: &Hashes, new: &Hashes, add: bool) -> Result<()> {
    for (k, v) in old {
        if new.get(k) != Some(v) {
            return Err(format!("evidence changed, missing or no longer referenced: {k}. Preserve original and register new output separately.").into());
        }
    }
    if !add && let Some(k) = new.keys().find(|k| !old.contains_key(*k)) {
        return Err(format!("unsealed evidence {k}; review then run cargo research seal").into());
    }
    Ok(())
}
fn render(c: &Catalog) -> String {
    let mut s = String::from(
        "# Cosmos research catalog\n\nGenerated from the JSON records with `cargo research index`. [Guide](README.md) · [Review protocol](../docs/FRONTIER_REVIEW.md) · [Validation](../docs/SCIENTIFIC_REQUIREMENTS.md)\n\n",
    );
    for (kind, _, label) in DIRS {
        s += &format!(
            "### [{label}](#{}), {} records\n\n",
            label.to_lowercase().replace(' ', "-"),
            c.keys().filter(|id| id.starts_with(kind)).count()
        );
        for (id, r) in c.iter().filter(|(id, _)| id.starts_with(kind)) {
            s += &format!(
                "- [{id}](#{}) · **{}** · {}\n",
                id.to_lowercase(),
                r.status,
                r.title
            );
        }
        s.push('\n');
    }
    for (kind, dir, label) in DIRS {
        s += &format!("## {label}\n\n");
        for (id, r) in c.iter().filter(|(id, _)| id.starts_with(kind)) {
            let link = |x: &str| format!("[{x}](#{})", x.to_lowercase());
            let kind_label = match kind {
                "EXP" => "Result",
                "ADR" => "Decision",
                _ => "Assumption",
            };
            s += &format!(
                "### {id}\n\n**{}** · {} · {} · [record](../{dir}/{id}.json)\n\n**{kind_label}** {}\n\n**Why** {}\n\n**Alternatives** {}\n\n**Limits** {}\n\n**Revisit** {}\n\n",
                r.title,
                r.date,
                r.status,
                r.summary,
                r.rationale,
                r.alternatives,
                r.limits,
                r.revisit
            );
            if let Some(design) = &r.design {
                s += &format!("**Design** {design}. {}\n\n", r.reproduce.as_ref().unwrap());
            }
            if r.runner.is_some() {
                s += &format!("**Isolated run** `cargo research run {id}`\n\n");
            }
            if !r.depends_on.is_empty() {
                s += &format!(
                    "**Depends on** {}\n\n",
                    r.depends_on
                        .iter()
                        .map(|x| link(x))
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
            }
            let related = c
                .values()
                .filter(|x| x.depends_on.contains(id))
                .map(|x| link(&x.id))
                .collect::<Vec<_>>();
            if !related.is_empty() {
                s += &format!("**Used by** {}\n\n", related.join(" · "));
            }
            if !r.evidence.is_empty() {
                s += &format!(
                    "**Evidence** {}\n\n",
                    r.evidence
                        .iter()
                        .map(|x| format!("[{}](../{x})", x.rsplit('/').next().unwrap()))
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
            }
            if !r.commits.is_empty() {
                s += &format!(
                    "**Git** {}\n\n",
                    r.commits
                        .iter()
                        .map(|x| format!("`{}`", &x[..10]))
                        .collect::<Vec<_>>()
                        .join(" → ")
                );
            }
        }
    }
    s.trim_end().to_string() + "\n"
}
fn lane_status(doc: &Value) -> Result<BTreeMap<String, bool>> {
    let mut v = BTreeMap::new();
    for criterion in doc["criteria"].as_array().ok_or("missing lane criteria")? {
        let id = criterion["id"]
            .as_str()
            .and_then(|id| id.split_whitespace().next())
            .ok_or("no criterion id")?;
        let pass = criterion["pass"].as_bool().ok_or("invalid lane verdict")?;
        if v.insert(id.to_string(), pass).is_some() {
            return Err(format!("duplicate {id}").into());
        }
    }
    if v.keys().cloned().collect::<Vec<_>>() != (1..=9).map(|x| format!("A{x}")).collect::<Vec<_>>()
    {
        return Err("expected A1–A9 exactly once".into());
    }
    Ok(v)
}
fn compare(candidate: &str) -> Result<()> {
    let old: Value = read_json(LANE)?;
    let new: Value = read_json(candidate)?;
    compare_documents(&old, &new)
}
fn compare_documents(old: &Value, new: &Value) -> Result<()> {
    for key in ["schema", "snapshots_periods", "moon_period"] {
        if old[key] != new[key] {
            return Err(format!("incompatible {key}").into());
        }
    }
    let runs = |v: &Value| -> Result<Vec<String>> {
        let mut rows = Vec::new();
        for r in v["runs"].as_array().ok_or("missing runs")? {
            rows.push(serde_json::to_string(&[
                &r["id"],
                &r["seed"],
                &r["steps_per_inner_orbit"],
                &r["moon_a"],
                &r["dt"],
                &r["initial_counts_r"],
            ])?);
        }
        rows.sort();
        Ok(rows)
    };
    if runs(old)? != runs(new)? {
        return Err("incompatible fixtures or steps".into());
    }
    let base = lane_status(old)?;
    let current = lane_status(new)?;
    for gate in old["criteria"].as_array().unwrap() {
        if !new["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == gate["id"] && x["detail"].as_str().is_some_and(|s| !s.is_empty()))
        {
            return Err("changed criterion or missing details".into());
        }
    }
    for (id, pass) in &current {
        println!("{id} {} -> {}", base[id], pass);
    }
    if current.values().any(|v| !*v) {
        return Err("candidate does not pass every lane and trust criterion".into());
    }
    println!(
        "All declared criteria pass. Review the protocol, thresholds and raw measurements before adoption."
    );
    Ok(())
}
fn audit(c: &Catalog) -> Result<()> {
    let old: Hashes = read_json(LOCK)?;
    compare_hashes(&old, &hashes(c)?, false)?;
    if fs::read_to_string(INDEX)?.replace("\r\n", "\n") != render(c) {
        return Err("stale catalog; run cargo research index".into());
    }
    let doc: Value = read_json(LANE)?;
    for (id, pass) in lane_status(&doc)? {
        if pass == matches!(id.as_str(), "A6" | "A8") {
            return Err(format!("unexpected historical {id} verdict").into());
        }
    }
    let cpu: Value = read_json("baselines/phase0a.json")?;
    let gates = cpu["accuracy"]["gates"]
        .as_array()
        .ok_or("missing CPU gates")?;
    if gates.len() != 8 || gates.iter().any(|g| g["pass"] != true) {
        return Err("expected all eight binary gates".into());
    }

    for f in fs::read_dir("baselines")? {
        let p = f?.path();
        if p.extension().is_some_and(|x| x == "json") {
            let key = p.to_string_lossy().replace('\\', "/");
            if !old.contains_key(&key) {
                eprintln!("Unregistered baseline {key}");
                continue;
            }
            let v: Value = read_json(&key)?;
            if let Some(source) = v["metadata"]["git_commit"]
                .as_str()
                .or_else(|| v["git_commit"].as_str())
                && !c.values().any(|r| {
                    r.evidence.contains(&key)
                        && r.id.starts_with("EXP")
                        && r.commits.iter().any(|s| s == source)
                })
            {
                return Err(format!("unlinked producer {source} in {key}").into());
            }
        }
    }
    println!(
        "Verified {} records, {} evidence files. Historical A6 and A8 failures preserved. No physics was rerun by this check.",
        c.len(),
        old.len()
    );
    Ok(())
}
fn execute(cmd: &mut Command) -> Result<()> {
    let status = cmd.status()?;
    if !status.success() {
        return Err(format!("{cmd:?} returned {status}").into());
    }
    Ok(())
}
fn bench(r: &Record) -> Result<()> {
    let kind = r
        .runner
        .as_deref()
        .ok_or("no automatic runner; see show for reproduction instructions")?;
    let package = if kind == "viewer" {
        "cosmos-viewer"
    } else {
        "cosmos-bench"
    };
    let root = env::current_dir()?;
    let target = root.join("target");
    let path = target.join("research-runs");
    fs::create_dir_all(&path)?;
    let path = path.join(format!(
        "{}-{}",
        r.id,
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&path)?;
    fs::create_dir(path.join("baselines"))?;
    let git = |args: &[&str]| -> Result<String> {
        let out = Command::new("git").args(args).output()?;
        if !out.status.success() {
            return Err("could not capture Git revision".into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_string())
    };
    let mut receipt = serde_json::json!({"experiment":r.id,"suite":kind,"git_commit":git(&["rev-parse","HEAD"])?,"git_dirty":!git(&["status","--porcelain"])?.is_empty(),"completed":false});
    let write_receipt = |value: &Value| -> Result<()> {
        fs::write(
            path.join("run.json"),
            serde_json::to_string_pretty(value)? + "\n",
        )?;
        Ok(())
    };
    write_receipt(&receipt)?;
    println!("Isolated outputs in {}", path.display());
    execute(
        Command::new("cargo")
            .args([
                "build",
                "--release",
                "--locked",
                "-p",
                package,
                "--target-dir",
            ])
            .arg(&target),
    )?;
    let mut app = Command::new(
        target
            .join("release")
            .join(format!("{package}{}", env::consts::EXE_SUFFIX)),
    );
    app.current_dir(&path);
    if kind == "viewer" {
        app.arg("--bench");
    } else {
        app.arg(kind);
    }
    execute(&mut app)?;
    receipt["completed"] = Value::Bool(true);
    write_receipt(&receipt)
}
fn validate(gpu: bool) -> Result<()> {
    execute(Command::new("cargo").args([
        "test",
        "--locked",
        "--manifest-path",
        "research/tool/Cargo.toml",
    ]))?;
    let mut test = Command::new("cargo");
    test.args(["test", "--locked"]);
    if gpu {
        test.env("COSMOS_REQUIRE_GPU", "1").args([
            "--workspace",
            "--tests",
            "--",
            "--test-threads=1",
        ]);
    } else {
        test.args(["-p", "cosmos-core", "-p", "cosmos-reference"]);
    }
    execute(&mut test)?;
    execute(Command::new("cargo").args([
        "run",
        "--release",
        "--locked",
        "-p",
        "cosmos-bench",
        "--",
        "check",
        "baselines/phase0a.json",
    ]))
}
fn main() -> Result<()> {
    env::set_current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let a: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = a.iter().map(String::as_str).collect();
    let c = load()?;
    match args.as_slice() {
        [] | ["help"] | ["--help"] => println!(
            "cargo research list [--json] | show ID | impact ID | check | validate [gpu] | compare FILE | run EXP-ID | index | seal"
        ),
        ["list", "--json"] => println!("{}", serde_json::to_string_pretty(&c)?),
        ["list"] => {
            for r in c.values() {
                println!("{}  {:<12} {}", r.id, r.status, r.title)
            }
        }
        ["show", id] => println!(
            "{}",
            serde_json::to_string_pretty(c.get(*id).ok_or("unknown record")?)?
        ),
        ["impact", id] => {
            for k in impact(id, &c)? {
                println!("{}  {}", k, c[&k].title)
            }
        }
        ["index"] => fs::write(INDEX, render(&c))?,
        ["seal"] => {
            let old: Hashes = read_json(LOCK)?;
            let new = hashes(&c)?;
            compare_hashes(&old, &new, true)?;
            fs::write(LOCK, serde_json::to_string_pretty(&new)? + "\n")?;
            println!("Added {} evidence files", new.len() - old.len());
        }
        ["check"] => audit(&c)?,
        ["validate"] | ["validate", "gpu"] => {
            audit(&c)?;
            validate(args.len() == 2)?;
        }
        ["run", id] => {
            audit(&c)?;
            bench(c.get(*id).ok_or("unknown record")?)?;
        }
        ["compare", path] => {
            audit(&c)?;
            compare(path)?;
        }
        _ => return Err("unknown request; see cargo research help".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn record() -> Record {
        serde_json::from_str(include_str!("../../experiments/EXP-013.json")).unwrap()
    }
    #[test]
    fn ids_dates_and_design() {
        assert!(valid_date("2024-02-29"));
        for bad in ["2026-02-29", "2026-04-31", "2026-13-01", "2026-1-01"] {
            assert!(!valid_date(bad));
        }
        assert!(!valid_id("EXP-000", "EXP"));
        let mut r = record();
        assert!(validate_record(&r, "EXP").is_ok());
        r.commits.clear();
        assert!(validate_record(&r, "EXP").is_err());
        let mut r = record();
        r.evidence.retain(|p| !p.contains("protocol"));
        assert!(validate_record(&r, "EXP").is_err());
    }
    #[test]
    fn graph_and_impact() {
        let mut c = Catalog::new();
        for (k, deps) in [
            ("a", vec![]),
            ("b", vec!["a"]),
            ("c", vec!["b"]),
            ("d", vec![]),
        ] {
            let mut r = record();
            r.depends_on = deps.into_iter().map(String::from).collect();
            c.insert(k.into(), r);
        }
        let walk = |c: &Catalog| visit("c", c, &mut BTreeSet::new(), &mut BTreeSet::new());
        assert!(walk(&c).is_ok());
        assert_eq!(
            impact("a", &c).unwrap(),
            BTreeSet::from(["a".into(), "b".into(), "c".into()])
        );
        c.get_mut("a").unwrap().depends_on.push("c".into());
        assert!(walk(&c).is_err());
        c.remove("a");
        assert!(walk(&c).is_err());
    }
    #[test]
    fn seal_is_additive() {
        let a = Hashes::from([("a".into(), "1".into())]);
        let mut b = a.clone();
        b.insert("b".into(), "2".into());
        assert!(compare_hashes(&a, &b, true).is_ok());
        assert!(compare_hashes(&a, &b, false).is_err());
        assert!(compare_hashes(&b, &a, true).is_err());
        b.insert("a".into(), "3".into());
        assert!(compare_hashes(&a, &b, true).is_err());
    }
    fn fixture() -> Value {
        let gates: Vec<_> = (1..=9)
            .map(|i| json!({"id":format!("A{i} test"),"pass":true,"detail":"result"}))
            .collect();
        json!({"schema":"test","snapshots_periods":[1],"moon_period":1,"runs":[{"id":"run","seed":1,"steps_per_inner_orbit":16,"moon_a":1,"dt":0.1,"initial_counts_r":[1]}],"criteria":gates})
    }
    #[test]
    fn malformed_gates_fail() {
        let mut f = fixture();
        f["criteria"][1]["id"] = json!("A1 again");
        assert!(lane_status(&f).is_err());
        let mut f = fixture();
        f["criteria"].as_array_mut().unwrap().pop();
        assert!(lane_status(&f).is_err());
    }
    #[test]
    fn compare_fixtures_before_verdicts() {
        let f = fixture();
        let mut g = f.clone();
        assert!(compare_documents(&f, &g).is_ok());
        g["runs"][0]["seed"] = json!(2);
        assert!(compare_documents(&f, &g).is_err());
        g = f.clone();
        g["criteria"][5]["pass"] = json!(false);
        assert!(compare_documents(&f, &g).is_err());
        g = f.clone();
        g["criteria"][5]["id"] = json!("A6 changed");
        assert!(compare_documents(&f, &g).is_err());
    }
}
