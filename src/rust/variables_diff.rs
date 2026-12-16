//! Summarise the variables added/removed between two revisions of the
//! distributed files under `dist/` (default: last git tag -> working tree).
//!
//! Reads the dist JSON (default `dist/merged-slim.json`), collects the
//! variable names, and reports additions, removals and case-only renames,
//! annotating each with its family (mysql / mariadb / both / aurora) derived
//! from the documentation hosts referenced in `urls`.
//!
//! Used by `scripts/make-release.sh` to fill the draft release body, and
//! runnable directly as `mariadb-mysql-kbs variables-diff`.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::Command;

pub const DEFAULT_FILE: &str = "dist/merged-slim.json";

pub struct Options {
    pub from: Option<String>,
    pub to: Option<String>,
    pub file: String,
    pub limit: usize,
    pub json: bool,
    pub fail_on_removed: bool,
}

struct Dist {
    names: BTreeSet<String>,
    families: BTreeMap<String, String>,
}

pub fn run(opts: Options) {
    let from = match opts.from.clone().or_else(last_tag) {
        Some(rev) => rev,
        None => {
            eprintln!("error: no git tag found; pass --from <rev>");
            std::process::exit(1);
        }
    };

    let before = load(Some(from.as_str()), &opts.file).unwrap_or_else(|| Dist {
        names: BTreeSet::new(),
        families: BTreeMap::new(),
    });
    let after = load(opts.to.as_deref(), &opts.file).unwrap_or_else(|| Dist {
        names: BTreeSet::new(),
        families: BTreeMap::new(),
    });

    if before.names.is_empty() && after.names.is_empty() {
        eprintln!("error: could not read {} at {from} or target", opts.file);
        std::process::exit(1);
    }

    let added: Vec<String> = after.names.difference(&before.names).cloned().collect();
    let removed: Vec<String> = before.names.difference(&after.names).cloned().collect();
    let (added, removed, renamed) = split_renames(added, removed);
    let target = opts.to.clone().unwrap_or_else(|| "working tree".to_string());

    let fam_added = families_for(&added, &after.families, &before.families);
    let fam_removed = families_for(&removed, &before.families, &after.families);

    if opts.json {
        let payload = json!({
            "file": opts.file,
            "from": from,
            "to": target,
            "added": added.iter().map(|n| json!({"name": n, "family": fam_added.get(n)})).collect::<Vec<_>>(),
            "removed": removed.iter().map(|n| json!({"name": n, "family": fam_removed.get(n)})).collect::<Vec<_>>(),
            "renamed": renamed.iter().map(|(o, n)| json!({
                "from": o,
                "to": n,
                "family": after.families.get(n).or_else(|| before.families.get(o)),
            })).collect::<Vec<_>>(),
            "total_before": before.names.len(),
            "total_after": after.names.len(),
        });
        println!("{}", serde_json::to_string_pretty(&payload).unwrap_or_default());
    } else {
        println!("# Variables diff {from} → {target} ({})", opts.file);
        println!(
            "Added: {} | Removed: {} | Renamed: {} | Total now: {}",
            added.len(),
            removed.len(),
            renamed.len(),
            after.names.len()
        );
        println!();
        for line in list_block("Added", &added, opts.limit, '+', &fam_added) {
            println!("{line}");
        }
        println!();
        for line in list_block("Removed", &removed, opts.limit, '-', &fam_removed) {
            println!("{line}");
        }
        if !renamed.is_empty() {
            println!();
            println!("Renamed / re-cased ({}):", renamed.len());
            for (old, new) in renamed.iter().take(opts.limit) {
                let fam = after
                    .families
                    .get(new)
                    .or_else(|| before.families.get(old))
                    .map_or("unknown", String::as_str);
                println!("  ~ {old} → {new}  [{fam}]");
            }
            if renamed.len() > opts.limit {
                println!("  … and {} more", renamed.len() - opts.limit);
            }
        }
    }

    if opts.fail_on_removed && !removed.is_empty() {
        std::process::exit(2);
    }
}

fn list_block(
    title: &str,
    names: &[String],
    limit: usize,
    marker: char,
    families: &BTreeMap<String, String>,
) -> Vec<String> {
    if names.is_empty() {
        return vec![format!("{title}: none")];
    }
    let mut lines = vec![format!("{title} ({}):", names.len())];
    for name in names.iter().take(limit) {
        let fam = families.get(name).map_or("unknown", String::as_str);
        lines.push(format!("  {marker} {name}  [{fam}]"));
    }
    if names.len() > limit {
        lines.push(format!(
            "  … and {} more (use --limit to show more)",
            names.len() - limit
        ));
    }
    lines
}

fn families_for(
    names: &[String],
    primary: &BTreeMap<String, String>,
    fallback: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    names
        .iter()
        .map(|name| {
            let fam = primary
                .get(name)
                .or_else(|| fallback.get(name))
                .cloned()
                .unwrap_or_else(|| "unknown".to_string());
            (name.clone(), fam)
        })
        .collect()
}

/// Detect case-only renames (e.g. `wsrep_OSU_method` -> `wsrep_osu_method`).
fn split_renames(added: Vec<String>, removed: Vec<String>) -> (Vec<String>, Vec<String>, Vec<(String, String)>) {
    let added_by_lower: BTreeMap<String, &String> = added.iter().map(|n| (n.to_lowercase(), n)).collect();
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut matched_added: BTreeSet<String> = BTreeSet::new();
    let mut remaining_removed: Vec<String> = Vec::new();
    for old in removed {
        match added_by_lower.get(&old.to_lowercase()) {
            Some(new) if new.as_str() != old => {
                renamed.push((old, (*new).clone()));
                matched_added.insert((*new).clone());
            }
            Some(new) => {
                matched_added.insert((*new).clone());
            }
            None => remaining_removed.push(old),
        }
    }
    let remaining_added: Vec<String> = added.into_iter().filter(|n| !matched_added.contains(n)).collect();
    (remaining_added, remaining_removed, renamed)
}

fn load(rev: Option<&str>, path: &str) -> Option<Dist> {
    let text = match rev {
        Some(rev) => git_show(rev, path)?,
        None => fs::read_to_string(path).ok()?,
    };
    let doc: Value = serde_json::from_str(&text).ok()?;
    let urls: Vec<&str> = doc
        .get("urls")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    let mut names = BTreeSet::new();
    let mut families = BTreeMap::new();
    if let Some(vars) = doc.get("vars").and_then(Value::as_object) {
        for (name, entry) in vars {
            names.insert(name.clone());
            let mut hosts: BTreeSet<&str> = BTreeSet::new();
            // merged-slim: ids are "urlIndex#anchor" strings.
            if let Some(ids) = entry.get("ids").and_then(Value::as_array) {
                for id in ids {
                    if let Some(index) = id.as_str().and_then(|s| s.split('#').next()) {
                        if let Ok(index) = index.parse::<usize>() {
                            if let Some(url) = urls.get(index) {
                                hosts.insert(host_of(url));
                            }
                        }
                    }
                }
            }
            // merged-ultraslim: links carry `u` = url index.
            for key in ["a", "links"] {
                if let Some(links) = entry.get(key).and_then(Value::as_array) {
                    for link in links {
                        if let Some(index) = link.get("u").and_then(Value::as_u64) {
                            if let Some(url) = urls.get(index as usize) {
                                hosts.insert(host_of(url));
                            }
                        }
                    }
                }
            }
            families.insert(name.clone(), family_label(&hosts));
        }
    }
    Some(Dist { names, families })
}

fn host_of(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("")
}

fn family_label(hosts: &BTreeSet<&str>) -> String {
    let has_mariadb = hosts.iter().any(|h| h.contains("mariadb.com"));
    let has_mysql = hosts.iter().any(|h| h.contains("mysql.com"));
    let has_aurora = hosts
        .iter()
        .any(|h| h.contains("aws.amazon.com") || h.contains("amazonaws.com"));
    let base = match (has_mariadb, has_mysql) {
        (true, true) => "both",
        (true, false) => "mariadb",
        (false, true) => "mysql",
        (false, false) => "",
    };
    let label = match (base.is_empty(), has_aurora) {
        (false, true) => format!("{base}+aurora"),
        (false, false) => base.to_string(),
        (true, true) => "aurora".to_string(),
        (true, false) => String::new(),
    };
    if label.is_empty() {
        "unknown".to_string()
    } else {
        label
    }
}

fn last_tag() -> Option<String> {
    let out = Command::new("git")
        .args(["describe", "--tags", "--abbrev=0"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let tag = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!tag.is_empty()).then_some(tag)
}

fn git_show(rev: &str, path: &str) -> Option<String> {
    let out = Command::new("git")
        .args(["show", &format!("{rev}:{path}")])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
