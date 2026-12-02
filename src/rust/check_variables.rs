//! Check which system/status variables a running MySQL/MariaDB server exposes
//! that are missing from the knowledge-base data.
//!
//! Versions are discovered autonomously from the Docker Hub registry API using
//! the crate's HTTP client (`ureq`), then each selected major.minor image is run
//! with the `docker` CLI, queried with `SHOW GLOBAL VARIABLES` and
//! `SHOW GLOBAL STATUS`, and compared against `data/variables/<repo>-*.json`.
//!
//! A "missing" name is a candidate: servers expose build-, plugin- and
//! version-specific variables the reference docs intentionally do not cover, so
//! review the output rather than adding everything.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use ureq::Agent;

const UA: &str =
    "mariadb-mysql-kbs-bot (+https://github.com/williamdes/mariadb-mysql-kbs; williamdes+mariadb-mysql-kbs@wdes.fr)";
const HUB_AUTH: &str = "https://auth.docker.io/token?service=registry.docker.io&scope=repository:library";
const HUB_REGISTRY: &str = "https://registry-1.docker.io/v2/library";
const DATA_DIR: &str = "data/variables";

#[derive(Clone, Copy, Debug)]
pub enum Family {
    All,
    MySql,
    MariaDB,
}

/// Docker Hub repository name and the major-version range considered valid for
/// each family (filters out unrelated numeric tags such as Docker's `26.x`).
fn repos(family: Family) -> Vec<(&'static str, RangeInclusive<u32>)> {
    match family {
        Family::All => vec![("mysql", 5..=9), ("mariadb", 10..=13)],
        Family::MySql => vec![("mysql", 5..=9)],
        Family::MariaDB => vec![("mariadb", 10..=13)],
    }
}

pub struct Options {
    pub latest_per_major: bool,
    pub versions: Vec<String>,
    pub timeout: u64,
    pub keep_images: bool,
    pub output: Option<String>,
}

struct VersionReport {
    repo: String,
    tag: String,
    system_total: usize,
    status_total: usize,
    missing_system: Vec<String>,
    missing_status: Vec<String>,
}

pub fn run(family: Family, opts: Options) {
    if Command::new("docker").arg("version").output().is_err() {
        eprintln!("error: the `docker` CLI is not available");
        std::process::exit(1);
    }
    if !Path::new(DATA_DIR).is_dir() {
        eprintln!("error: {DATA_DIR} not found; run from the repository root");
        std::process::exit(1);
    }

    let agent = http_agent();
    let mut report: Vec<VersionReport> = Vec::new();

    for (repo, majors) in repos(family) {
        println!("fetching {repo} tags from Docker Hub ...");
        let tags = match fetch_tags(&agent, repo) {
            Ok(tags) => tags,
            Err(err) => {
                eprintln!("error: cannot list {repo} tags: {err}");
                continue;
            }
        };
        let available = major_minor(&tags, &majors);
        let selected = select(&available, &opts.versions, opts.latest_per_major);
        let documented = documented_names(repo);
        println!(
            "{repo}: {} version(s) available, checking {} | {} documented names",
            available.len(),
            selected.len(),
            documented.len()
        );

        for tag in selected {
            match check_version(repo, &tag, &documented, opts.timeout, opts.keep_images) {
                Ok(item) => report.push(item),
                Err(err) => eprintln!("{repo}:{tag}  ERROR: {err}"),
            }
        }
    }

    summarize(&report);
    if let Some(path) = opts.output {
        let payload: Vec<Value> = report
            .iter()
            .map(|r| {
                json!({
                    "repo": r.repo,
                    "version": r.tag,
                    "system_total": r.system_total,
                    "status_total": r.status_total,
                    "missing_system": r.missing_system,
                    "missing_status": r.missing_status,
                })
            })
            .collect();
        match serde_json::to_string_pretty(&payload) {
            Ok(text) => match fs::write(&path, text + "\n") {
                Ok(()) => println!("full report written to {path}"),
                Err(err) => eprintln!("error writing {path}: {err}"),
            },
            Err(err) => eprintln!("error serializing report: {err}"),
        }
    }
}

fn http_agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into()
}

fn fetch_tags(agent: &Agent, repo: &str) -> Result<Vec<String>, String> {
    let auth_url = format!("{HUB_AUTH}/{repo}:pull");
    let token = get_json(agent, &auth_url, None)?;
    let token = token["token"].as_str().ok_or("no token in auth response")?.to_string();

    let mut url = format!("{HUB_REGISTRY}/{repo}/tags/list?n=1000");
    let mut tags: Vec<String> = Vec::new();
    for _ in 0..50 {
        let mut response = agent
            .get(&url)
            .header("User-Agent", UA)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?;
        let next = response
            .headers()
            .get("link")
            .and_then(|v| v.to_str().ok())
            .and_then(next_link);
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("read {url}: {e}"))?;
        let value: Value = serde_json::from_str(&body).map_err(|e| format!("parse {url}: {e}"))?;
        if let Some(list) = value["tags"].as_array() {
            for tag in list {
                if let Some(text) = tag.as_str() {
                    tags.push(text.to_string());
                }
            }
        }
        match next {
            Some(next_url) => url = next_url,
            None => break,
        }
    }
    Ok(tags)
}

fn get_json(agent: &Agent, url: &str, bearer: Option<&str>) -> Result<Value, String> {
    let mut request = agent.get(url).header("User-Agent", UA);
    if let Some(token) = bearer {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let mut response = request.call().map_err(|e| format!("GET {url}: {e}"))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("read {url}: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("parse {url}: {e}"))
}

/// Extract the `rel="next"` URL from a Docker registry `Link` header.
fn next_link(header: &str) -> Option<String> {
    let start = header.find('<')? + 1;
    let end = header[start..].find('>')? + start;
    Some(header[start..end].to_string())
}

/// Keep only `major.minor` tags whose major version is in `majors`, sorted.
fn major_minor(tags: &[String], majors: &RangeInclusive<u32>) -> Vec<String> {
    let mut set: BTreeSet<(u32, u32)> = BTreeSet::new();
    for tag in tags {
        if let Some((major, minor)) = tag.split_once('.') {
            if minor.contains('.') {
                continue;
            }
            if let (Ok(major), Ok(minor)) = (major.parse::<u32>(), minor.parse::<u32>()) {
                if majors.contains(&major) {
                    set.insert((major, minor));
                }
            }
        }
    }
    set.into_iter()
        .map(|(major, minor)| format!("{major}.{minor}"))
        .collect()
}

fn select(available: &[String], wanted: &[String], latest_per_major: bool) -> Vec<String> {
    if !wanted.is_empty() {
        let wanted: BTreeSet<&String> = wanted.iter().collect();
        return available
            .iter()
            .filter(|version| wanted.contains(version))
            .cloned()
            .collect();
    }
    if latest_per_major {
        let mut newest: BTreeMap<u32, String> = BTreeMap::new();
        for version in available {
            if let Some(major) = version.split('.').next().and_then(|m| m.parse::<u32>().ok()) {
                newest.insert(major, version.clone());
            }
        }
        return newest.into_values().collect();
    }
    available.to_vec()
}

/// Union of every `name` in `data/variables/<repo>-*.json`.
fn documented_names(repo: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let prefix = format!("{repo}-");
    let Ok(entries) = fs::read_dir(DATA_DIR) else {
        return names;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if !file_name.starts_with(&prefix) || !file_name.ends_with(".json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(list) = value["data"].as_array() {
            for item in list {
                if let Some(name) = item["name"].as_str() {
                    names.insert(name.to_string());
                }
            }
        }
    }
    names
}

fn check_version(
    repo: &str,
    tag: &str,
    documented: &BTreeSet<String>,
    timeout: u64,
    keep_images: bool,
) -> Result<VersionReport, String> {
    let docker_ref = format!("{repo}:{tag}");
    let name = format!("kbs-check-{repo}-{}", tag.replace('.', "_"));
    println!("\n=== {docker_ref} ===");

    let _ = docker(&["rm", "-f", &name]);
    let mut args: Vec<String> = vec!["run".into(), "-d".into(), "--name".into(), name.clone()];
    let password_var = if repo == "mysql" {
        "MYSQL_ROOT_PASSWORD=root"
    } else {
        "MARIADB_ROOT_PASSWORD=root"
    };
    args.push("-e".into());
    args.push(password_var.into());
    args.push(docker_ref.clone());
    let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
    let started = docker(&args_ref);
    if !matches!(started, Ok(ref out) if out.status.success()) {
        let _ = docker(&["rm", "-f", &name]);
        return Err("docker run failed".to_string());
    }

    let result = (|| -> Result<VersionReport, String> {
        let client = detect_client(&name);
        wait_ready(&name, client, timeout)?;
        let system = query_names(&name, client, "SHOW GLOBAL VARIABLES")?;
        let status = query_names(&name, client, "SHOW GLOBAL STATUS")?;
        let missing_system: Vec<String> = system.difference(documented).cloned().collect();
        let missing_status: Vec<String> = status.difference(documented).cloned().collect();
        println!(
            "  system: {} ({} missing) | status: {} ({} missing)",
            system.len(),
            missing_system.len(),
            status.len(),
            missing_status.len()
        );
        for (label, missing) in [("system", &missing_system), ("status", &missing_status)] {
            if !missing.is_empty() {
                let shown: Vec<&str> = missing.iter().take(40).map(String::as_str).collect();
                println!(
                    "  missing {label} ({}): {}{}",
                    missing.len(),
                    shown.join(", "),
                    if missing.len() > shown.len() { " ..." } else { "" }
                );
            }
        }
        Ok(VersionReport {
            repo: repo.to_string(),
            tag: tag.to_string(),
            system_total: system.len(),
            status_total: status.len(),
            missing_system,
            missing_status,
        })
    })();

    let _ = docker(&["rm", "-f", &name]);
    if !keep_images {
        let _ = docker(&["rmi", &docker_ref]);
    }
    result
}

/// The MariaDB image ships only the `mariadb` client; the MySQL image only
/// `mysql`. Pick whichever exists in the running container.
fn detect_client(name: &str) -> &'static str {
    for client in ["mariadb", "mysql"] {
        if docker(&["exec", name, client, "--version"])
            .map(|out| out.status.success())
            .unwrap_or(false)
        {
            return client;
        }
    }
    "mysql"
}

fn wait_ready(name: &str, client: &str, timeout: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(timeout);
    while Instant::now() < deadline {
        let ready = docker(&["exec", name, client, "-uroot", "-proot", "-N", "-B", "-e", "SELECT 1"])
            .map(|out| out.status.success())
            .unwrap_or(false);
        if ready {
            return Ok(());
        }
        let exited = docker(&["inspect", "-f", "{{.State.Status}}", name])
            .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "exited")
            .unwrap_or(false);
        if exited {
            let logs = docker(&["logs", "--tail", "15", name])
                .map(|out| String::from_utf8_lossy(&out.stderr).to_string())
                .unwrap_or_default();
            return Err(format!("container exited during startup: {}", logs.trim()));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(format!("server not ready within {timeout}s"))
}

fn query_names(name: &str, client: &str, statement: &str) -> Result<BTreeSet<String>, String> {
    let out = docker(&["exec", name, client, "-uroot", "-proot", "-N", "-B", "-e", statement])
        .map_err(|e| format!("query failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let mut names = BTreeSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(cell) = line.split('\t').next() {
            if !cell.is_empty() {
                names.insert(cell.to_string());
            }
        }
    }
    Ok(names)
}

fn docker(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("docker").args(args).output()
}

fn summarize(report: &[VersionReport]) {
    println!("\n=== summary ===");
    if report.is_empty() {
        println!("  (nothing checked)");
        return;
    }
    for item in report {
        println!(
            "  {}:{}  missing system={} status={}",
            item.repo,
            item.tag,
            item.missing_system.len(),
            item.missing_status.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{major_minor, next_link, select};

    #[test]
    fn parses_next_link() {
        let header = "<https://registry-1.docker.io/v2/library/mysql/tags/list?last=8.0&n=1000>; rel=\"next\"";
        assert_eq!(
            next_link(header).as_deref(),
            Some("https://registry-1.docker.io/v2/library/mysql/tags/list?last=8.0&n=1000")
        );
        assert_eq!(next_link("no link here"), None);
    }

    #[test]
    fn keeps_only_major_minor_in_range() {
        let tags: Vec<String> = [
            "8.0",
            "8.0.43",
            "8.4",
            "9.7",
            "26.10",
            "latest",
            "8.4-oraclelinux9",
            "5.7",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(major_minor(&tags, &(5..=9)), ["5.7", "8.0", "8.4", "9.7"]);
    }

    #[test]
    fn selects_requested_and_latest_per_major() {
        let available: Vec<String> = ["8.0", "8.3", "8.4", "9.1", "9.7"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let wanted = vec!["8.4".to_string(), "10.11".to_string()];
        assert_eq!(select(&available, &wanted, false), ["8.4"]);
        assert_eq!(select(&available, &[], true), ["8.4", "9.7"]);
        assert_eq!(select(&available, &[], false), available);
    }
}
