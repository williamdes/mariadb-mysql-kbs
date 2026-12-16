use select::{
    document::Document,
    node::Node,
    predicate::{Attr, Class, Name, Predicate},
};

use crate::{
    cleaner,
    data::{KbParsedEntry, Page, PageProcess, QueryResponse},
};

// MariaDB documentation moved to a GitBook-backed site under
// https://mariadb.com/docs/server/. The old /kb/en/ URLs only redirect
// reliably for a subset of pages — others land on a search results page.
// We therefore list each page with its concrete new docs URL.
//
// The `name` field is preserved as it was historically so the JSON file
// names on disk stay stable (e.g. mariadb-aria-server-status-variables.json).
//
// Pages that have no equivalent on the new docs site at all are intentionally
// omitted (e.g. pbxt-system-variables, galera-cluster-{system,status}-variables,
// mariadb-audit-plugin-system-variables). Their JSON files are preserved
// untouched from the previous extraction.
const DOCS_BASE: &str = "https://mariadb.com/docs/server/";

const PAGES: &[Page] = &[
    // --- storage engine system variables ---
    Page {
        url: "server-usage/storage-engines/aria/aria-system-variables",
        name: "aria-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/connect/connect-system-variables",
        name: "connect-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/myisam-storage-engine/myisam-system-variables",
        name: "myisam-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/myrocks/myrocks-system-variables",
        name: "myrocks-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/mroonga/mroonga-system-variables",
        name: "mroonga-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/s3-storage-engine/s3-storage-engine-system-variables",
        name: "s3-storage-engine-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/spider/spider-system-variables",
        name: "spider-server-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/legacy-storage-engines/cassandra/cassandra-system-variables",
        name: "cassandra-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/legacy-storage-engines/tokudb/tokudb-system-variables",
        name: "tokudb-system-variables",
    },
    Page {
        url: "server-usage/storage-engines/innodb/innodb-system-variables",
        name: "xtradbinnodb-server-system-variables",
    },

    // --- storage engine status variables ---
    Page {
        url: "server-usage/storage-engines/aria/aria-status-variables",
        name: "aria-server-status-variables",
    },
    Page {
        url: "server-usage/storage-engines/myrocks/myrocks-status-variables",
        name: "myrocks-status-variables",
    },
    Page {
        url: "server-usage/storage-engines/mroonga/mroonga-status-variables",
        name: "mroonga-status-variables",
    },
    Page {
        url: "server-usage/storage-engines/legacy-storage-engines/cassandra/cassandra-status-variables",
        name: "cassandra-status-variables",
    },
    Page {
        url: "server-usage/storage-engines/legacy-storage-engines/tokudb/tokudb-status-variables",
        name: "tokudb-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/innodb-status-variables",
        name: "xtradbinnodb-server-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/spider-status-variables",
        name: "spider-server-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/sphinx-status-variables",
        name: "sphinx-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/ssltls-status-variables",
        name: "ssltls-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/oqgraph-system-and-status-variables",
        name: "oqgraph-system-and-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/semisynchronous-replication-plugin-status-variables",
        name: "semisynchronous-replication-plugin-status-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/buffers-caches-and-threads/thread-pool/thread-pool-system-status-variables",
        name: "thread-pool-system-and-status-variables",
    },
    Page {
        url: "ha-and-performance/standard-replication/replication-and-binary-log-status-variables",
        name: "replication-and-binary-log-status-variables",
    },
    Page {
        url: "reference/system-tables/performance-schema/performance-schema-status-variables",
        name: "performance-schema-status-variables",
    },
    Page {
        url: "reference/plugins/mariadb-audit-plugin/mariadb-audit-plugin-status-variables",
        name: "mariadb-audit-plugin-status-variables",
    },
    Page {
        url: "server-management/variables-and-modes/server-status-variables",
        name: "server-status-variables",
    },

    // --- server / cross-cutting system variables ---
    Page {
        url: "server-management/variables-and-modes/server-system-variables",
        name: "server-system-variables",
    },
    Page {
        url: "security/encryption/data-in-transit-encryption/ssltls-system-variables",
        name: "ssltls-system-variables",
    },
    Page {
        url: "reference/system-tables/performance-schema/performance-schema-system-variables",
        name: "performance-schema-system-variables",
    },
    Page {
        url: "reference/plugins/mariadb-audit-plugin/mariadb-audit-plugin-options-and-system-variables",
        name: "mariadb-audit-plugin-options-and-system-variables",
    },
    Page {
        url: "ha-and-performance/standard-replication/replication-and-binary-log-system-variables",
        name: "replication-and-binary-log-server-system-variables",
    },
    Page {
        url: "ha-and-performance/standard-replication/semisynchronous-replication",
        name: "semisynchronous-replication-system-variables",
    },
    Page {
        url: "ha-and-performance/standard-replication/gtid",
        name: "gtid-system-variables",
    },
    Page {
        url: "reference/sql-structure/temporal-tables/system-versioned-tables",
        name: "versioned-tables-system-variables",
    },
    Page {
        url: "reference/sql-structure/nosql/handlersocket/handlersocket-configuration-options",
        name: "handlersocket-configuration-options-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/optimization-and-tuning-compression/storage-engine-independent-column-compression",
        name: "storage-engine-independent-column-compression-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/query-optimizations/statistics-for-optimizing-queries/user-statistics",
        name: "user-statistics-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/system-variables/sql-error-log-system-variables-and-options",
        name: "sql-error-log-plugin-variables",
    },

    // --- galera (hosted under a separate docs subsite) ---
    Page {
        url: "https://mariadb.com/docs/galera-cluster/reference/galera-cluster-system-variables",
        name: "galera-cluster-system-variables",
    },
    Page {
        url: "https://mariadb.com/docs/galera-cluster/reference/galera-cluster-status-variables",
        name: "galera-cluster-status-variables",
    },

    // --- plugins ---
    Page {
        url: "reference/plugins/authentication-plugins/authentication-plugin-gssapi",
        name: "authentication-plugin-gssapi-variables",
    },
    Page {
        url: "reference/plugins/authentication-plugins/authentication-with-pluggable-authentication-modules-pam/authentication-plugin-pam",
        name: "authentication-plugin-pam-variables",
    },
    Page {
        url: "security/encryption/data-at-rest-encryption/key-management-and-encryption-plugins/aws-key-management-encryption-plugin",
        name: "aws-key-management-encryption-plugin-variables",
    },
    Page {
        url: "security/encryption/data-at-rest-encryption/key-management-and-encryption-plugins/file-key-management-encryption-plugin",
        name: "file-key-management-encryption-plugin-variables",
    },
    Page {
        url: "reference/plugins/password-validation-plugins/cracklib-password-check-plugin",
        name: "cracklib-password-check-plugin-variables",
    },
    Page {
        url: "reference/plugins/password-validation-plugins/simple-password-check-plugin",
        name: "simple-password-check-plugin-variables",
    },
    Page {
        url: "reference/plugins/other-plugins/disks-plugin",
        name: "disks-plugin-variables",
    },
    Page {
        url: "reference/plugins/other-plugins/feedback-plugin",
        name: "feedback-plugin-variables",
    },
    Page {
        url: "reference/plugins/other-plugins/query-cache-information-plugin",
        name: "query-cache-information-plugin-variables",
    },
    Page {
        url: "reference/plugins/other-plugins/query-response-time-plugin",
        name: "query-response-time-plugin-variables",
    },
    // --- variables that only have their own dedicated reference page ---
    Page {
        url: "security/limiting-size-of-created-disk-temporary-files-and-tables/max_tmp_session_space_usage-system-variable",
        name: "max-tmp-session-space-usage",
    },
    Page {
        url: "security/limiting-size-of-created-disk-temporary-files-and-tables/max_tmp_total_space_usage-system-variable",
        name: "max-tmp-total-space-usage",
    },
    Page {
        url: "reference/sql-structure/vectors/vector-system-variables",
        name: "vector-system-variables",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/query-optimizations/optimizer_adjust_secondary_key_costs",
        name: "optimizer-adjust-secondary-key-costs",
    },
    Page {
        url: "server-management/server-monitoring-logs/slow-query-log/log_slow_always_query_time-system-variable",
        name: "log-slow-always-query-time",
    },
    Page {
        url: "ha-and-performance/optimization-and-tuning/query-optimizer/the-optimizer-cost-model-from-mariadb-11-0",
        name: "optimizer-cost-model-system-variables",
    },
];

pub fn get_pages() -> Vec<PageProcess<'static>> {
    PAGES
        .iter()
        .map(|p| PageProcess {
            url: if p.url.starts_with("http") {
                p.url.to_string()
            } else {
                DOCS_BASE.to_owned() + p.url
            },
            name: p.name.to_string(),
            data_type: "variables",
        })
        .collect()
}

// Known field names in the order we try to match them. Longer/more specific
// labels come first so e.g. "Default Value" wins over "Default".
const KNOWN_FIELD_KEYS: &[&str] = &[
    "Default Value - 64 bit",
    "Default Value - 32 bit",
    "Default Table Value",
    "Default Session Value",
    "Default Value",
    "Default",
    "Range - 64-bit",
    "Range - 64 bit",
    "Range - 64bit",
    "Range - 32-bit",
    "Range - 32 bit",
    "Range - 32bit",
    "Range (Windows)",
    "Range",
    "Valid Values",
    "Valid values",
    "Valid Vales",
    "Data Type",
    "Type",
    "Command line",
    "Commandline",
    "Command-line",
    "Access type",
    "DSN parameter name",
    "Related Variables",
    "Read-Only",
    "Read Only",
    "Size limit",
    "Minimum Value",
    "Re-introduced",
    "See Also",
    "See also",
    "Description",
    "Scope",
    "Dynamic",
    "Introduced",
    "Removed",
    "Deprecated",
    "Alias",
    "Notes",
    "Note",
    "Documentation",
    "Unix",
    "Windows",
];

/// Strip a trailing `" (...)"` annotation (typically a version note like
/// "(until MySQL 4.1.1)") from a CLI string. Returns the input unchanged
/// when the trailing parens are part of the flag's own syntax (i.e. there
/// is no space before the opening paren).
fn strip_trailing_paren_note(s: &str) -> String {
    let s = s.trim_end();
    if !s.ends_with(')') {
        return s.to_string();
    }
    if let Some(open) = s.rfind(" (") {
        // Make sure the closing ')' actually pairs with this " (".
        if s[open + 2..].rfind(')') == Some(s.len() - open - 3) {
            return s[..open].trim_end().to_string();
        }
    }
    s.to_string()
}

/// Best-effort split of an `<li>` text into (key, value) for the new docs
/// format. The site is mostly "Key: value", but a few entries lack the colon
/// (e.g. "Range <code>0</code> to <code>4294967295</code>").
fn split_key_value_no_strong(li_text: &str) -> Option<(String, String)> {
    if let Some((k, v)) = li_text.split_once(':') {
        return Some((k.trim().to_string(), v.trim().to_string()));
    }
    for key in KNOWN_FIELD_KEYS {
        if let Some(rest) = li_text.strip_prefix(key) {
            // The key must be followed by whitespace or end-of-text — otherwise
            // we'd e.g. match "Range" against "RangeFoo".
            if rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace()) {
                return Some((key.to_string(), rest.trim().to_string()));
            }
        }
    }
    None
}

fn process_li(mut entry: KbParsedEntry, li_node: Node) -> KbParsedEntry {
    let li_text: String = li_node.text();
    let (mut key_name, row_value): (String, String) = match li_node.find(Name("strong")).next() {
        // Legacy KB format: <strong>Key:</strong> value
        Some(strong) => {
            let k = strong.text();
            let v = li_text
                .split_once(k.as_str())
                .map(|x| x.1.trim().to_string())
                .unwrap_or_default();
            (k, v)
        }
        // New docs (GitBook) format: <p>Key: value</p>
        None => match split_key_value_no_strong(li_text.trim()) {
            Some(kv) => kv,
            None => return entry,
        },
    };

    key_name = key_name.to_lowercase().replace(':', "").trim().to_string();

    match key_name.as_str() {
        "dynamic" | "access type" => {
            entry.dynamic =
                Some(row_value.to_lowercase() == "yes" || row_value.to_lowercase() == "can be changed dynamically");
        }
        "data type" | "type" => {
            if li_node.find(Name("code")).count() == 1 {
                let code_text = li_node
                    .find(Name("code"))
                    .next()
                    .unwrap()
                    .text()
                    .to_lowercase()
                    .trim()
                    .to_string();
                // A <code> holding an example assignment (e.g. "Set (… for
                // example <code>wsrep_mode=X,Y</code>)") is not the type label;
                // fall back to the full row text.
                entry.r#type = Some(if code_text.contains('=') {
                    row_value.to_lowercase().trim().to_string()
                } else {
                    code_text
                });
            } else {
                entry.r#type = Some(row_value.to_lowercase().trim().to_string());
            }

            if entry.r#type == Some("number".to_string()) {
                entry.r#type = Some("integer".to_string());
            }

            if entry.r#type != Some(String::new()) {
                entry.r#type = cleaner::clean_type(entry.r#type.unwrap());
            }
            if entry.r#type == Some(String::new()) {
                entry.r#type = None;
            }
            if entry.r#type == Some("numeric".to_string()) {
                entry.r#type = Some("integer".to_string());
            }
        }
        "default value" | "default" | "default value - 64 bit" => {
            if li_node.find(Name("code")).count() == 1 && cleaner::is_valid_default(row_value.as_ref()) {
                entry.default = Some(cleaner::clean_default(
                    li_node.find(Name("code")).next().unwrap().text().trim().to_string(),
                ));
            } else {
                entry.default = Some(cleaner::clean_default(row_value));
            }
        }
        "commandline" | "command-line" | "command line" => {
            if li_node.find(Name("code")).count() >= 1 {
                // Pick the form that's faithful to the HTML:
                //   - When the codes live in a *nested* <ul> they're enumerated
                //     per-version variants ("Command line:" → <ul><li>--flag=name
                //     </li><li>--flag=[0|1]</li></ul>). Join with ", ".
                //   - Otherwise, if row_value starts with the first code we
                //     trust row_value as-is — that preserves natural separators
                //     (or absence of one, e.g.
                //     `<code>--flag=</code><code>value</code>` where the
                //     placeholder value is in its own adjacent <code>).
                //   - Otherwise the codes are scattered across unrelated
                //     wrapper markup (old KB pages with multi-version variants
                //     in sibling <p>s); keep only the first one.
                let codes: Vec<String> = li_node
                    .find(Name("code"))
                    .map(|c| c.text().trim().to_string())
                    .filter(|c| !c.is_empty())
                    .collect();
                let has_nested_ul = li_node.find(Name("ul")).next().is_some();
                let row_trimmed = row_value.trim();
                // Compute the text "leftover" after the "Command line:" key
                // and all <code> contents — if substantial, the codes are
                // surrounded by version annotations (e.g. "MariaDB starting
                // with 10.4.3") so we keep only the first variant. Otherwise
                // the codes are clean alternatives and we join with ",".
                let mut leftover = row_value.clone();
                for c in &codes {
                    leftover = leftover.replacen(c, "", 1);
                }
                let leftover_has_text = leftover.chars().any(char::is_alphanumeric);

                let raw = if has_nested_ul && !leftover_has_text {
                    codes.join(",")
                } else if has_nested_ul {
                    // Version-annotated variants — keep just the first.
                    codes.first().cloned().unwrap_or_default()
                } else {
                    match codes.first() {
                        Some(first) if row_trimmed.starts_with(first.as_str()) => {
                            // Normalize "<flag> or <flag>" → "<flag>,<flag>".
                            let s = row_trimmed.replace(" or ", ",");
                            // Strip trailing " (annotation)" — typically a
                            // version note like "(until MySQL 4.1.1)" that
                            // doesn't belong in the cli string.
                            strip_trailing_paren_note(&s)
                        }
                        Some(first) => first.clone(),
                        None => String::new(),
                    }
                };
                let lc = raw.to_lowercase();
                let cleaned = if lc == "no" || lc == "none" || lc == "n/a" || lc == "no commandline option" {
                    None
                } else {
                    cleaner::clean_cli(raw, true)
                };
                entry.cli = cleaned.filter(|c| !c.is_empty());
            } else if row_value.to_lowercase() != "no"
                && row_value.to_lowercase() != "none"
                && row_value.to_lowercase() != "n/a"
                && row_value.to_lowercase() != "no commandline option"
            {
                entry.cli = cleaner::clean_cli(row_value, true);
            }
        }

        "scope" => {
            let scope = row_value.to_lowercase().trim().to_string();
            if !scope.is_empty() {
                let values: Vec<String> = scope
                    .split(',')
                    .map(str::to_lowercase)
                    .filter(|item| item.contains("session") || item.contains("global"))
                    .map(|item| {
                        if item.contains("session") {
                            return "session".to_string();
                        } else if item.contains("global") {
                            return "global".to_string();
                        }

                        String::new()
                    })
                    .collect();
                entry.scope = Some(values);
            }
            if entry.scope.is_some() {
                // TODO: cleanup scope
                //entry.scope = entry.scope.filter(|e| e == "0" || e.is_some());
            }
        }
        "valid values" | "valid vales" => {
            // Handle typo on log_slow_disabled_statements
            // The new docs site sometimes nests subsequent fields
            // (Default Value, Range, …) inside "Valid Values:" by mistake.
            // Detect that case so we don't claim those nested <code> values
            // as the actual valid values — process_ul will recurse separately.
            let misnested_fields = li_node.find(Name("ul")).any(|ul| {
                ul.find(Name("li")).any(|nested_li| {
                    let t = nested_li.text();
                    let t = t.trim();
                    KNOWN_FIELD_KEYS
                        .iter()
                        .any(|k| t.starts_with(k) && t[k.len()..].starts_with(':'))
                })
            });
            if li_node.find(Name("code")).next().is_some() && !misnested_fields {
                let mut values = vec![];
                for code_node in li_node.find(Name("code")) {
                    values.push(code_node.text());
                }
                // The new docs often packs the whole list into a single
                // <code> ("A, B, C") — flatten that into N entries to match
                // the historical extraction shape.
                if values.len() == 1 && values[0].contains(',') {
                    values = values[0]
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                entry.valid_values = Some(values);
            } else if !misnested_fields {
                let clean_value = cleaner::clean_text_valid_values(row_value.trim().to_string());
                if !clean_value.is_empty() {
                    entry.valid_values = Some(clean_value.split(',').map(|el| el.trim().to_string()).collect());
                }
            }
        }
        "minimum value" => {
            entry.init_range();
            if let Some(ref mut r) = entry.range {
                r.try_fill_from(row_value);
            }
        }
        "range" | "range - 64 bit" | "range - 64-bit" | "range - 64bit" | "range (windows)" => {
            if li_node.find(Name("code")).next().is_some() {
                let mut values = vec![];
                for code_node in li_node.find(Name("code")).filter(|e| e.text().trim() != "") {
                    values.push(code_node.text());
                }
                if values.len() == 1 {
                    let first_value = values.first().expect("Should have a first value");
                    if first_value.contains('-') {
                        // try x-y
                        entry.init_range();
                        if let Some(ref mut r) = entry.range {
                            let range = first_value.split_once('-').unwrap();

                            r.try_fill_from(range.0.to_string());
                            r.try_fill_to(range.1.to_string());
                        }
                    }
                    if first_value.contains("to") {
                        // try x to y
                        entry.init_range();
                        if let Some(ref mut r) = entry.range {
                            let range = first_value.split_once("to").unwrap();

                            r.try_fill_from(range.0.to_string());
                            r.try_fill_to(range.1.to_string());
                        }
                    }
                    if li_node.text().contains("upwards") {
                        // try x upwards
                        entry.init_range();
                        if let Some(ref mut r) = entry.range {
                            r.try_fill_from(first_value.clone());
                            r.to_upwards = Some("upwards".to_string());
                        }
                    }
                } else if values.len() == 2 {
                    entry.init_range();
                    if let Some(ref mut r) = entry.range {
                        r.try_fill_from(values.first().unwrap().clone());
                        r.try_fill_to(values.last().unwrap().clone());
                    }
                } else if values.len() == 4 {
                    // from <code>0</code> to <code>16</code> (version x.y.z)
                    // from <code>0</code> to <code>10</code> (version a.b.c)

                    // "from" values are equal
                    if values.first() == values.get(2) {
                        entry.init_range();
                        if let Some(ref mut r) = entry.range {
                            r.try_fill_from(values.first().unwrap().clone());
                        }
                    }

                    // "to" values are equal
                    if values.last() == values.get(1) {
                        entry.init_range();
                        if let Some(ref mut r) = entry.range {
                            r.try_fill_to(values.last().unwrap().clone());
                        }
                    }
                } else {
                    eprintln!("range: {}", values.len());
                }
            }
        }
        "description" => {
            entry.has_description = true;

            if entry.r#type.is_none() {
                entry.r#type = cleaner::clean_type(row_value.to_lowercase());
            }
        }
        "removed" => {
            entry.is_removed = true;
        }
        "introduced"
        | "range - 32 bit"
        | "range - 32-bit"
        | "range - 32bit"
        | "size limit"
        | "see also"
        | "deprecated"
        | "re-introduced"
        | "default value - 32 bit"
        | "default table value"
        | "default session value"
        | "dsn parameter name"
        | "related variables"
        | "documentation"
        | "read only"
        | "read-only"
        | "alias"
        | "unix"
        | "windows"
        | "notes" => {}
        _key => {
            eprintln!("missing: {key_name} -> {row_value}");
        }
    }

    entry
}

fn process_ul(mut entry: KbParsedEntry, ul_node: Node) -> KbParsedEntry {
    let ul_index = ul_node.index();
    let li_nodes = ul_node
        .find(Name("li"))
        // Only direct <li> children of this <ul> — exclude nested lists,
        // which will be recursed into below.
        .filter(|li| li.parent().is_some_and(|p| p.index() == ul_index));

    for li in li_nodes {
        entry = process_li(entry, li);

        // The new docs site sometimes nests subsequent fields (e.g. Default
        // Value, Range) inside the <ul> that visually follows "Valid Values:".
        // Recurse so we still pick those fields up at this entry's level.
        for nested in li.find(Name("ul")).filter(|n| n.find(Name("li")).next().is_some()) {
            entry = process_ul(entry, nested);
        }
    }

    entry
}

fn process_block(header_node: Node) -> KbParsedEntry {
    // Prefer the <code> child for the name (new docs format wraps it in <code>,
    // and the surrounding wrapper may contribute hidden glyphs to .text()).
    let name = header_node
        .find(Name("code"))
        .next()
        .map(|c| c.text().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| header_node.text().trim().to_string());

    let mut entry = KbParsedEntry {
        is_removed: false,
        has_description: false,
        cli: None,
        default: None,
        dynamic: None,
        id: Some(header_node.attr("id").unwrap().to_string()),
        name: Some(name),
        scope: None,
        r#type: None,
        valid_values: None,
        range: None,
    };

    let mut node_count = 30;
    let mut node_cur: Option<Node> = Some(header_node);

    loop {
        // Current node is None exit
        if node_cur.is_none() {
            break;
        }
        // Move cursor to previous and bump count
        node_cur = node_cur.unwrap().next();
        node_count -= 1;
        // If still is None or count too low exit
        if node_cur.is_none() || node_count < 1 {
            break;
        }

        let n = node_cur.unwrap();

        // We hit the next header (legacy KB or new docs format)
        if n.is(Class("anchored_heading")) || n.is(Class("heading")) {
            break;
        }

        if n.is(Name("ul")) && n.find(Name("li")).next().is_some() {
            entry = process_ul(entry, n);
        } else if n.is(Name("div")) {
            // The new docs occasionally wraps a variable's field list in a
            // tabbed widget (e.g. innodb_doublewrite has a "Current" tab and
            // a "< MariaDB 11.0.6" tab). Walk into the div and process any
            // <ul> that looks like a field list.
            for inner_ul in n
                .find(Name("ul"))
                .filter(|u| u.find(Name("li")).next().is_some_and(|li| !li.text().trim().is_empty()))
            {
                entry = process_ul(entry, inner_ul);
            }
        }
    }

    /*
    const ulElementList = $(element).nextUntil('.anchored_heading');
    if (ulElementList.find('li > strong').length === 0) {
        return { id: null };
    }*/

    entry
}

pub fn extract_mariadb_from_text(qr: QueryResponse) -> Vec<KbParsedEntry> {
    let document = Document::from(qr.body.as_str());
    // Status variables keep the capitalisation `SHOW GLOBAL STATUS` reports
    // (e.g. Ssl_accept_renegotiates); system variables do not.
    let is_status_page = qr.url.contains("status-variables");

    let mut entries: Vec<KbParsedEntry> = document
        .find(Class("anchored_heading").or(Class("heading")))
        .filter(|elem| elem.is(Name("h3")) || elem.is(Name("h4")))
        .filter(|elem| elem.attr("id").is_some())
        // Handle an edge case for https://mariadb.com/kb/en/temporal-data-tables/
        .filter(|elem| elem.text().trim() != "SELECT" && elem.attr("id").unwrap() != "select")
        .filter(|elem| elem.text().trim() != "system-variables" && elem.attr("id").unwrap() != "system-variables")
        .map(|header_node| process_block(header_node))
        // MariaDB system-variable names are case-insensitive and a running server
        // exposes them fully lowercased, but the docs stylise some headings
        // (wsrep_certify_nonPK, wsrep_OSU_method, …). `name` is the canonical key
        // (matched case-sensitively by Search::getVariable and
        // check-server-variables), so reuse the already-lowercase anchor id when
        // only the casing differs.
        .map(|mut entry| {
            if !is_status_page {
                if let (Some(name), Some(id)) = (entry.name.as_mut(), entry.id.as_ref()) {
                    let has_inner_upper = name.char_indices().any(|(i, c)| i > 0 && c.is_uppercase());
                    if has_inner_upper && name.to_lowercase() == id.as_str() {
                        *name = id.clone();
                    }
                }
            }
            entry
        })
        .filter(|entry| {
            entry.r#type.is_some()
                || entry.default.is_some()
                || entry.dynamic.is_some()
                || entry.has_description
                || entry.is_removed
        })
        .collect();

    // Dedicated GitBook "one variable per page" reference pages (e.g.
    // log_slow_always_query_time) have an <h1> + property <ul> but no
    // <h3>/<h4 id="..."> anchor, so the loop above yields nothing.
    if entries.is_empty() {
        entries.extend(extract_dedicated_variable_page(&document, &qr.url));
    }

    // Tables styled as GitBook ARIA grids (e.g. the 11.0 optimizer cost model)
    // are not anchored headings, so the loop above never sees them.
    entries.extend(extract_aria_variable_table(&document));

    resolve_aliases(&document, &mut entries);

    entries
}

/// Some variables are documented only as "An alias for `<other>`" (e.g.
/// `tmp_table_size` -> `tmp_memory_table_size`), without their own property
/// list. Inherit the missing fields from the target entry on the same page so
/// the alias still carries `type`/`default`/`scope`.
fn resolve_aliases(document: &Document, entries: &mut [KbParsedEntry]) {
    let mut links: Vec<(String, String)> = Vec::new();
    for heading in document.find(Class("anchored_heading").or(Class("heading"))) {
        if !(heading.is(Name("h3")) || heading.is(Name("h4"))) {
            continue;
        }
        let Some(id) = heading.attr("id") else {
            continue;
        };
        let mut cur = heading;
        let mut count = 30;
        while let Some(next) = cur.next() {
            cur = next;
            count -= 1;
            if count < 1 || cur.is(Class("anchored_heading")) || cur.is(Class("heading")) {
                break;
            }
            if let Some(target) = alias_target_in(&cur) {
                links.push((id.to_string(), target));
                break;
            }
        }
    }

    for (alias_id, target_name) in links {
        let source = entries
            .iter()
            .find(|e| e.name.as_deref() == Some(target_name.as_str()))
            .map(|e| {
                (
                    e.r#type.clone(),
                    e.default.clone(),
                    e.scope.clone(),
                    e.dynamic,
                    e.valid_values.clone(),
                    e.range.clone(),
                )
            });
        let Some((type_, default_, scope_, dynamic_, valid_values_, range_)) = source else {
            continue;
        };
        if let Some(entry) = entries.iter_mut().find(|e| e.id.as_deref() == Some(alias_id.as_str())) {
            if entry.r#type.is_none() {
                entry.r#type = type_;
            }
            if entry.default.is_none() {
                entry.default = default_;
            }
            if entry.scope.is_none() {
                entry.scope = scope_;
            }
            if entry.dynamic.is_none() {
                entry.dynamic = dynamic_;
            }
            if entry.valid_values.is_none() {
                entry.valid_values = valid_values_;
            }
            if entry.range.is_none() {
                entry.range = range_;
            }
            entry.has_description = true;
        }
    }
}

/// If `node` (or a `p`/`li` inside it) says "An alias for `<code>X</code>`",
/// return `X`.
fn alias_target_in(node: &Node) -> Option<String> {
    let mut candidates: Vec<Node> = Vec::new();
    if node.is(Name("p")) || node.is(Name("li")) {
        candidates.push(*node);
    }
    candidates.extend(node.find(Name("p")));
    candidates.extend(node.find(Name("li")));
    for cand in candidates {
        if !cand.text().contains("An alias for") {
            continue;
        }
        // The target is a link (`<a>`) or inline code (`<code>`).
        for selector in [Name("a"), Name("code")] {
            if let Some(target_node) = cand.find(selector).next() {
                let target = target_node.text().trim().to_string();
                if !target.is_empty() && !target.contains(char::is_whitespace) {
                    return Some(target);
                }
            }
        }
    }
    None
}

/// Fallback for GitBook "one variable per page" reference pages whose variable
/// has no heading anchor (e.g. log_slow_always_query_time): an `<h1>` plus a
/// property `<ul>`. The name comes from the URL slug; the property list is run
/// through the existing `process_ul` so `type` is set from the `Data Type:` row.
fn extract_dedicated_variable_page(document: &Document, url: &str) -> Vec<KbParsedEntry> {
    let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let Some(name) = slug
        .strip_suffix("-system-variable")
        .or_else(|| slug.strip_suffix("-status-variable"))
    else {
        return Vec::new();
    };
    if name.is_empty() {
        return Vec::new();
    }

    // Require a real property list: the first <ul> containing a `Data Type:`
    // (or `Command line:`) row. Site navigation <ul>s never match.
    let Some(ul) = document.find(Name("ul")).find(|ul| {
        ul.find(Name("li")).any(|li| {
            let text = li.text();
            let text = text.trim();
            text.starts_with("Data Type:") || text.starts_with("Command line:")
        })
    }) else {
        return Vec::new();
    };

    let entry = process_ul(
        KbParsedEntry {
            is_removed: false,
            has_description: false,
            cli: None,
            default: None,
            dynamic: None,
            id: Some(name.to_string()),
            name: Some(name.to_string()),
            scope: None,
            r#type: None,
            valid_values: None,
            range: None,
        },
        ul,
    );

    if entry.r#type.is_some()
        || entry.default.is_some()
        || entry.dynamic.is_some()
        || entry.has_description
        || entry.is_removed
    {
        vec![entry]
    } else {
        Vec::new()
    }
}

/// Some GitBook pages document a whole family of variables in one ARIA "grid
/// table" (`div[role=table]`/`[role=row]`/`[role=cell]`, not a real `<table>`)
/// instead of one anchored `<h4>` + "Properties" `<ul>` per variable. The
/// MariaDB 11.0 optimizer cost-model page is such a page: its columns are
/// `Variable | Type | Description`, where "Type" is the *scope* (`Engine` =
/// GLOBAL, `Session` = GLOBAL + SESSION), not the SQL data type.
fn extract_aria_variable_table(document: &Document) -> Vec<KbParsedEntry> {
    let mut entries = Vec::new();

    for table in document.find(Attr("role", "table")) {
        let headers: Vec<String> = table
            .find(Attr("role", "columnheader"))
            .map(|n| n.text().trim().to_lowercase())
            .collect();
        if headers.len() != 3 || headers[0] != "variable" || headers[1] != "type" || headers[2] != "description" {
            continue;
        }

        for row in table.find(Attr("role", "row")) {
            // Header rows consist of `columnheader` children; data rows are
            // exactly three `cell` children.
            let cells: Vec<Node> = row.children().filter(|n| n.is(Attr("role", "cell"))).collect();
            if cells.len() != 3 {
                continue;
            }

            let name = cells[0].text().trim().to_lowercase();
            if !name.starts_with("optimizer_") {
                continue;
            }
            let kind = cells[1].text().trim().to_lowercase();
            let description = cells[2].text().trim().to_string();
            if description.is_empty() {
                continue;
            }

            entries.push(KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: None,
                default: None,
                // The page states every cost can be changed dynamically.
                dynamic: Some(true),
                // Table rows have no id of their own; anchor them at the
                // table's section heading so the generated #fragment resolves.
                id: Some("description-of-the-different-cost-variables".to_string()),
                name: Some(name),
                scope: Some(if kind == "session" {
                    vec!["global".to_string(), "session".to_string()]
                } else {
                    vec!["global".to_string()]
                }),
                r#type: None,
                valid_values: None,
                range: None,
            });
        }
    }

    entries
}

#[cfg(test)]
mod tests {
    use crate::data::Range;

    // Note this useful idiom: importing names from outer (for mod tests) scope.
    use super::*;
    use pretty_assertions::assert_eq;
    use std::env;
    use std::fs;

    fn get_test_data(file_name: &str) -> String {
        let test_dir = env::current_dir().unwrap();
        fs::read_to_string(test_dir.to_str().unwrap().to_owned() + "/src/rust/data/" + file_name)
            .expect("Should have been able to read the test data file")
    }

    #[test]
    fn alias_inherits_properties_from_target() {
        // Some variables are documented only as "An alias for <other>".
        let html = r#"<div>
          <h4 id="tmp_memory_table_size" class="heading"><code>tmp_memory_table_size</code></h4>
          <ul>
            <li><p>Description: The maximum size of internal in-memory temporary tables.</p></li>
            <li><p>Command line: <code>--tmp-memory-table-size=#</code></p></li>
            <li><p>Scope: Global, Session</p></li>
            <li><p>Dynamic: Yes</p></li>
            <li><p>Data Type: <code>integer</code></p></li>
            <li><p>Default Value: <code>16777216</code></p></li>
          </ul>
          <h4 id="tmp_table_size" class="heading"><code>tmp_table_size</code></h4>
          <ul>
            <li><p>Description: An alias for <code>tmp_memory_table_size</code>.</p></li>
            <li><p>Command line: <code>--tmp-table-size=#</code></p></li>
          </ul>
        </div>"#;
        let entries = extract_mariadb_from_text(QueryResponse {
            body: html.to_string(),
            url: "https://mariadb.com/docs/server/server-management/variables-and-modes/server-system-variables"
                .to_string(),
        });
        let alias = entries
            .iter()
            .find(|e| e.name.as_deref() == Some("tmp_table_size"))
            .expect("alias entry should be extracted");
        assert_eq!(alias.r#type.as_deref(), Some("integer"));
        assert_eq!(alias.default.as_deref(), Some("16777216"));
        assert_eq!(alias.scope, Some(vec!["global".to_string(), "session".to_string()]));
    }

    #[test]
    fn extract_dedicated_page_without_heading() {
        // log_slow_always_query_time has an <h1> + property <ul> but no
        // heading anchor; the name must come from the URL slug.
        let html = r#"<div class="contents"><ul class="gb-block-list">
          <li><p>Description: Forces queries to be logged.</p></li>
          <li><p>Command line: <code>--log-slow-always-query-time=num</code></p></li>
          <li><p>Scope: Global, Session</p></li>
          <li><p>Dynamic: Yes</p></li>
          <li><p>Data Type: <code>numeric (double)</code></p></li>
          <li><p>Default Value: <code>31536000.000000</code></p></li>
          <li><p>Range: <code>0</code> to <code>31536000</code></p></li>
          <li><p>Introduced: MariaDB 11.7</p></li>
        </ul></div>"#;
        let entries = extract_mariadb_from_text(QueryResponse {
            body: html.to_string(),
            url: "https://mariadb.com/docs/server/server-management/server-monitoring-logs/slow-query-log/log_slow_always_query_time-system-variable".to_string(),
        });
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name.as_deref(), Some("log_slow_always_query_time"));
        assert_eq!(entries[0].id.as_deref(), Some("log_slow_always_query_time"));
        assert_eq!(entries[0].r#type.as_deref(), Some("integer"));
        assert_eq!(entries[0].cli.as_deref(), Some("--log-slow-always-query-time=num"));
        assert_eq!(entries[0].default.as_deref(), Some("31536000.000000"));
    }

    #[test]
    fn extract_optimizer_cost_model_grid_table() {
        let html = r#"<h2 id="description-of-the-different-cost-variables">Cost vars</h2>
        <div role="table">
          <div role="rowgroup"><div role="row">
            <div role="columnheader">Variable</div>
            <div role="columnheader">Type</div>
            <div role="columnheader">Description</div>
          </div></div>
          <div role="rowgroup">
            <div role="row">
              <div role="cell"><p>OPTIMIZER_DISK_READ_COST</p></div>
              <div role="cell"><p>Engine</p></div>
              <div role="cell"><p>Time in microseconds to read a 4K block.</p></div>
            </div>
            <div role="row">
              <div role="cell"><p>optimizer_where_cost</p></div>
              <div role="cell"><p>Session</p></div>
              <div role="cell"><p>Cost of evaluating a WHERE clause.</p></div>
            </div>
          </div>
        </div>"#;
        let entries = extract_mariadb_from_text(QueryResponse {
            body: html.to_string(),
            url: "https://mariadb.com/docs/server/ha-and-performance/optimization-and-tuning/query-optimizer/the-optimizer-cost-model-from-mariadb-11-0".to_string(),
        });
        assert_eq!(entries.len(), 2);
        let disk = entries
            .iter()
            .find(|e| e.name.as_deref() == Some("optimizer_disk_read_cost"))
            .unwrap();
        assert_eq!(disk.scope, Some(vec!["global".to_string()]));
        assert_eq!(disk.dynamic, Some(true));
        let r#where = entries
            .iter()
            .find(|e| e.name.as_deref() == Some("optimizer_where_cost"))
            .unwrap();
        assert_eq!(r#where.scope, Some(vec!["global".to_string(), "session".to_string()]));
    }

    #[test]
    fn system_variable_name_casing_is_canonicalised() {
        // The docs stylise wsrep_OSU_method but the server/key is lowercase.
        let html = r#"<h4 id="wsrep_osu_method" class="heading">
          <code>wsrep_OSU_method</code></h4>
        <ul><li><p>Data Type: enum</p></li><li><p>Default Value: TOI</p></li></ul>"#;
        let entries = extract_mariadb_from_text(QueryResponse {
            body: html.to_string(),
            url: "https://mariadb.com/docs/galera-cluster/reference/galera-cluster-system-variables".to_string(),
        });
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name.as_deref(), Some("wsrep_osu_method"));
    }

    #[test]
    fn test_case_1() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_1.html"),
            url: "https://example.com".to_string(),
        });
        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--query-cache-size=#".to_string()),
                    default: Some("1M (>= MariaDB, 10.1.7), 0 (<= MariaDB 10.1.6), (although frequently given a default value in some setups)".to_string()),
                    dynamic: Some(true),
                    id: Some("query_cache_size".to_string()),
                    name: Some("query_cache_size".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: Some(vec!["0".to_string()]),
                    range: None,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_2() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_2.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("query-cache-strip-comments".to_string()),
                default: Some("OFF".to_string()),
                dynamic: Some(true),
                id: Some("query_cache_strip_comments".to_string()),
                name: Some("query_cache_strip_comments".to_string()),
                scope: Some(vec!["session".to_string(), "global".to_string()]),
                r#type: Some("boolean".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_3() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_3.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: None,
                default: None,
                dynamic: None,
                id: Some("ssl_accept_renegotiates".to_string()),
                name: Some("Ssl_accept_renegotiates".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_4() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_4.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--server-audit-events=value".to_string()),
                    default: Some("Empty string".to_string()),
                    dynamic: Some(true),
                    id: Some("server_audit_events".to_string()),
                    name: Some("server_audit_events".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("string".to_string()),
                    valid_values: Some(vec![
                        "CONNECT".to_string(),
                        "QUERY".to_string(),
                        "TABLE".to_string(),
                        "CONNECT".to_string(),
                        "QUERY".to_string(),
                        "TABLE".to_string(),
                        "QUERY_DDL".to_string(),
                        "QUERY_DML".to_string(),
                        "CONNECT".to_string(),
                        "QUERY".to_string(),
                        "TABLE".to_string(),
                        "QUERY_DDL".to_string(),
                        "QUERY_DML".to_string(),
                        "QUERY_DCL".to_string(),
                        "CONNECT".to_string(),
                        "QUERY".to_string(),
                        "TABLE".to_string(),
                        "QUERY_DDL".to_string(),
                        "QUERY_DML".to_string(),
                        "QUERY_DCL".to_string(),
                        "QUERY_DML_NO_SELECT".to_string(),
                    ]),
                    range: None,
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--server-audit-excl-users=value".to_string()),
                    default: Some("Empty string".to_string()),
                    dynamic: Some(true),
                    id: Some("server_audit_excl_users".to_string()),
                    name: Some("server_audit_excl_users".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("string".to_string()),
                    valid_values: None,
                    range: None,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_5() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_5.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    dynamic: Some(false),
                    id: Some("tokudb_version".to_string()),
                    name: Some("tokudb_version".to_string()),
                    r#type: Some("string".to_string()),
                    cli: None,
                    default: None,
                    range: None,
                    scope: None,
                    valid_values: None,
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    default: Some("1000".to_string()),
                    dynamic: Some(true),
                    id: Some("tokudb_write_status_frequency".to_string()),
                    name: Some("tokudb_write_status_frequency".to_string()),
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(0),
                        to: Some(4294967295),
                        from_f: None,
                        to_f: None,
                    }),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    cli: None,
                    valid_values: None,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_6() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_6.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--rpl-semi-sync-slave-trace_level[=#]".to_string()),
                    default: Some("32".to_string()),
                    dynamic: Some(true),
                    id: Some("rpl_semi_sync_slave_trace_level".to_string()),
                    name: Some("rpl_semi_sync_slave_trace_level".to_string()),
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(0),
                        to: Some(18446744073709551615),
                        from_f: None,
                        to_f: None,
                    }),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: true,
                    cli: Some("--rpl-semi-sync-master=value".to_string()),
                    default: Some("ON".to_string()),
                    id: Some("rpl_semi_sync_master".to_string()),
                    name: Some("rpl_semi_sync_master".to_string()),
                    r#type: Some("enumeration".to_string()),
                    valid_values: Some(vec![
                        "OFF".to_string(),
                        "ON".to_string(),
                        "FORCE".to_string(),
                        "FORCE_PLUS_PERMANENT".to_string()
                    ]),
                    range: None,
                    scope: None,
                    dynamic: None,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_7() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_7.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                dynamic: None,
                cli: Some("--wsrep-provider=value".to_string()),
                default: Some("None".to_string()),
                id: Some("wsrep_provider".to_string()),
                name: Some("wsrep_provider".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("string".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_8() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_8.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--tls-version=value".to_string()),
                default: Some("TLSv1.1,TLSv1.2,TLSv1.3".to_string()),
                dynamic: Some(false),
                id: Some("tls_version".to_string()),
                name: Some("tls_version".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("enumeration".to_string()),
                valid_values: Some(vec![
                    "TLSv1.0".to_string(),
                    "TLSv1.1".to_string(),
                    "TLSv1.2".to_string(),
                    "TLSv1.3".to_string()
                ]),
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_9() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_9.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--connect-work-size=#".to_string()),
                default: Some("67108864".to_string()),
                dynamic: Some(true),
                id: Some("connect_work_size".to_string()),
                name: Some("connect_work_size".to_string()),
                scope: Some(vec!["global".to_string(), "session".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: Some("upwards".to_string()),
                    from: Some(4194304),
                    from_f: None,
                    to: None,
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_10() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_10.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--wsrep-sync-wait=#".to_string()),
                default: Some("0".to_string()),
                dynamic: Some(true),
                id: Some("wsrep_sync_wait".to_string()),
                name: Some("wsrep_sync_wait".to_string()),
                scope: Some(vec!["global".to_string(), "session".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: Some(0),
                    from_f: None,
                    to: None,
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_11() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_11.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--lock-wait-timeout=#".to_string()),
                default: Some("86400 (1 day) >= MariaDB 10.2.4, , 31536000 (1 year) <= MariaDB 10.2.3".to_string()),
                dynamic: Some(true),
                id: Some("lock_wait_timeout".to_string()),
                name: Some("lock_wait_timeout".to_string()),
                scope: Some(vec!["global".to_string(), "session".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: None,
                    from_f: None,
                    to: Some(31536000),
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_12() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_12.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: None,
                default: None,
                dynamic: None,
                id: Some("wsrep_cert_index_size".to_string()),
                name: Some("wsrep_cert_index_size".to_string()),
                scope: None,
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_13() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_13.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--system-versioning-insert-history[={0|1}]".to_string()),
                default: Some("OFF".to_string()),
                dynamic: Some(true),
                id: Some("system_versioning_insert_history".to_string()),
                name: Some("system_versioning_insert_history".to_string()),
                scope: Some(vec!["global".to_string(), "session".to_string()]),
                r#type: Some("boolean".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_14() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_14.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: false,
                is_removed: false,
                cli: Some("--gtid-pos-auto-engines=value".to_string()),
                default: Some("empty".to_string()),
                dynamic: Some(true),
                id: Some("gtid_pos_auto_engines".to_string()),
                name: Some("gtid_pos_auto_engines".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("string".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn test_case_15() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_15.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--handlersocket-wrlock-timeout=\"value\"".to_string()),
                default: None,
                dynamic: Some(false),
                id: Some("handlersocket_wrlock_timeout".to_string()),
                name: Some("handlersocket_wrlock_timeout".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: Some(0),
                    to: Some(3600),
                    from_f: None,
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_16() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_16.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--innodb-fast-shutdown[=#]".to_string()),
                default: Some("1".to_string()),
                dynamic: Some(true),
                id: Some("innodb_fast_shutdown".to_string()),
                name: Some("innodb_fast_shutdown".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: Some(0),
                    to: None,
                    from_f: None,
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_17() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_17.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--innodb-fill-factor=#".to_string()),
                default: Some("100".to_string()),
                dynamic: Some(true),
                id: Some("innodb_fill_factor".to_string()),
                name: Some("innodb_fill_factor".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: Some(10),
                    to: Some(100),
                    from_f: None,
                    to_f: None,
                }),
            },],
            entries
        );
    }

    #[test]
    fn test_case_18() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_18.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: true,
                    cli: Some("innodb-buffer-pool-restore-at-startup".to_string()),
                    default: Some("0".to_string()),
                    dynamic: Some(true),
                    id: Some("innodb_buffer_pool_restore_at_startup".to_string()),
                    name: Some("innodb_buffer_pool_restore_at_startup".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(0),
                        to: Some(18446744073709547520),
                        from_f: None,
                        to_f: None,
                    }),
                },
                KbParsedEntry {
                    cli: Some("--myisam-mmap-size=#".to_string()),
                    default: Some("18446744073709547520".to_string()),
                    dynamic: Some(true),
                    id: Some("myisam_mmap_size".to_string()),
                    name: Some("myisam_mmap_size".to_string()),
                    range: Some(Range {
                        from: Some(7,),
                        from_f: None,
                        to: Some(18446744073709547520),
                        to_f: None,
                        to_upwards: None,
                    },),
                    scope: Some(vec!["global".to_string(), "session".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    has_description: true,
                    is_removed: false,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_19() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_19.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--spider-max-connections".to_string()),
                    default: None,
                    dynamic: Some(true),
                    id: Some("spider_max_connections".to_string()),
                    name: Some("spider_max_connections".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(0),
                        to: Some(99999),
                        from_f: None,
                        to_f: None,
                    }),
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--master-verify-checksum=[0|1]".to_string()),
                    default: Some("OFF (0)".to_string()),
                    dynamic: Some(true),
                    id: Some("master_verify_checksum".to_string()),
                    name: Some("master_verify_checksum".to_string()),
                    range: None,
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("boolean".to_string()),
                    valid_values: None,
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--ft-min-word-len=#".to_string()),
                    default: Some("4".to_string()),
                    dynamic: Some(false),
                    id: Some("ft_min_word_len".to_string()),
                    name: Some("ft_min_word_len".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(1),
                        to: None,
                        from_f: None,
                        to_f: None,
                    }),
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--handlersocket-epoll=\"value\"".to_string()),
                    default: Some("1".to_string()),
                    dynamic: Some(false),
                    id: Some("handlersocket_epoll".to_string()),
                    name: Some("handlersocket_epoll".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: Some(vec!["0".to_string(), "1".to_string()]),
                    range: None,
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_20() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_20.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--wsrep-debug[={NONE|SERVER|TRANSACTION|STREAMING|CLIENT}]".to_string(),),
                default: Some("NONE (>= MariaDB 10.4.3),  OFF (<= MariaDB 10.4.2)".to_string()),
                dynamic: Some(true),
                id: Some("wsrep_debug".to_string()),
                name: Some("wsrep_debug".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("enumeration".to_string()),
                valid_values: Some(vec![
                    "NONE".to_string(),
                    "SERVER".to_string(),
                    "TRANSACTION".to_string(),
                    "STREAMING".to_string(),
                    "CLIENT".to_string()
                ]),
                range: None,
            },],
            entries
        );
    }

    #[test]
    fn strip_trailing_paren_note_drops_version_annotation() {
        assert_eq!(
            strip_trailing_paren_note("--safe-show-database (until MySQL 4.1.1)"),
            "--safe-show-database"
        );
    }

    #[test]
    fn strip_trailing_paren_note_keeps_inline_paren_syntax() {
        // No leading space before "(" → it's part of the flag's own syntax.
        assert_eq!(strip_trailing_paren_note("--option(arg)"), "--option(arg)");
    }

    #[test]
    fn strip_trailing_paren_note_no_trailing_paren_is_noop() {
        assert_eq!(strip_trailing_paren_note("--wsrep-sync-wait=#"), "--wsrep-sync-wait=#");
    }

    #[test]
    fn test_case_24_strips_trailing_version_annotation() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_24.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--safe-show-database".to_string()),
                default: Some("OFF".to_string()),
                dynamic: Some(true),
                id: Some("safe_show_database".to_string()),
                name: Some("safe_show_database".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("boolean".to_string()),
                valid_values: None,
                range: None,
            }],
            entries
        );
    }

    #[test]
    fn test_case_23_nested_misplaced_fields() {
        // The new docs sometimes nests "Default Value" and "Range" under
        // "Valid Values:" as if they were sub-items. We should still extract
        // them at the entry level and not treat the inner codes as valid
        // values.
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_23.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--aria_group_commit_interval=#".to_string()),
                default: Some("0".to_string()),
                dynamic: Some(false),
                id: Some("aria_group_commit_interval".to_string()),
                name: Some("aria_group_commit_interval".to_string()),
                scope: Some(vec!["global".to_string()]),
                r#type: Some("integer".to_string()),
                valid_values: None,
                range: Some(Range {
                    to_upwards: None,
                    from: Some(0),
                    to: Some(4294967295),
                    from_f: None,
                    to_f: None,
                }),
            }],
            entries
        );
    }

    #[test]
    fn test_case_22_new_docs_format() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_22.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--aria-block-size=#".to_string()),
                    default: Some("8192".to_string()),
                    dynamic: Some(false),
                    id: Some("aria_block_size".to_string()),
                    name: Some("aria_block_size".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    range: None,
                },
                KbParsedEntry {
                    has_description: true,
                    is_removed: false,
                    cli: Some("--aria-checkpoint-interval=#".to_string()),
                    default: Some("30".to_string()),
                    dynamic: Some(true),
                    id: Some("aria_checkpoint_interval".to_string()),
                    name: Some("aria_checkpoint_interval".to_string()),
                    scope: Some(vec!["global".to_string()]),
                    r#type: Some("integer".to_string()),
                    valid_values: None,
                    range: Some(Range {
                        to_upwards: None,
                        from: Some(0),
                        to: Some(4294967295),
                        from_f: None,
                        to_f: None,
                    }),
                },
            ],
            entries
        );
    }

    #[test]
    fn test_case_21() {
        let entries = extract_mariadb_from_text(QueryResponse {
            body: get_test_data("mariadb_test_case_21.html"),
            url: "https://example.com".to_string(),
        });

        assert_eq!(
            vec![KbParsedEntry {
                has_description: true,
                is_removed: false,
                cli: Some("--transaction-read-only=#".to_string()),
                default: Some("OFF".to_string()),
                dynamic: Some(true),
                id: Some("tx_read_only".to_string()),
                name: Some("tx_read_only".to_string()),
                scope: Some(vec!["global".to_string(), "session".to_string()]),
                r#type: Some("boolean".to_string()),
                valid_values: None,
                range: None,
            },],
            entries
        );
    }
}
