use serde::Serialize;

use crate::cleaner;
use crate::extract::ExtractionType;

pub struct Page<'a> {
    pub url: &'a str,
    pub name: &'a str,
}

#[derive(Clone)]
pub struct PageProcess<'a> {
    pub url: String,
    pub name: String,
    pub data_type: &'a str,
}

impl PageProcess<'_> {
    pub fn is_mariadb_page(&self) -> bool {
        self.url.contains("mariadb.com")
    }
    pub fn is_mysql_aurora_page(&self) -> bool {
        self.url.contains("docs.aws.amazon.com")
    }
    pub fn get_data_prefix(&self) -> &'static str {
        if self.is_mariadb_page() {
            return "mariadb-";
        }
        if self.is_mysql_aurora_page() {
            return "mysql-aurora-";
        }
        "mysql-"
    }

    pub fn get_data_type(&self) -> ExtractionType {
        if self.is_mariadb_page() {
            return ExtractionType::MariaDB;
        }
        if self.is_mysql_aurora_page() {
            return ExtractionType::AuroraMySQL;
        }
        ExtractionType::MySQL
    }
}

pub struct QueryErrorResponse {
    pub url: Option<String>,
    pub code: Option<u16>,
    pub message: String,
}

pub struct QueryResponse {
    pub url: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Range {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<i128>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "from")]
    pub from_f: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<i128>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "to")]
    pub to_f: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "to")]
    pub to_upwards: Option<String>,
}

impl Range {
    pub fn try_fill_from(&mut self, mut val: String) {
        val = cleaner::clean_range_from_to(val);
        match val.parse::<i128>() {
            Ok(v) => self.from = Some(v),
            _ => {
                if let Ok(v) = val.parse::<f64>() {
                    self.from_f = Some(v)
                }
            }
        }
    }

    pub fn try_fill_to(&mut self, mut val: String) {
        val = cleaner::clean_range_from_to(val);
        match val.parse::<i128>() {
            Ok(v) => self.to = Some(v),
            _ => {
                if let Ok(v) = val.parse::<f64>() {
                    self.to_f = Some(v)
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct KbParsedEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "skip_serialize_range")]
    pub range: Option<Range>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "validValues")]
    pub valid_values: Option<Vec<String>>,
    #[serde(skip_serializing)]
    pub has_description: bool,
    #[serde(skip_serializing)]
    pub is_removed: bool,
}

impl KbParsedEntry {
    pub fn init_range(&mut self) {
        if self.range.is_none() {
            self.range = Some(Range {
                from: None,
                to: None,
                from_f: None,
                to_f: None,
                to_upwards: None,
            });
        }
    }
}

pub const fn skip_serialize_range(data: &std::option::Option<Range>) -> bool {
    if data.is_none() {
        return true;
    }
    if data.as_ref().unwrap().from.is_some()
        || data.as_ref().unwrap().from_f.is_some()
        || data.as_ref().unwrap().to.is_some()
        || data.as_ref().unwrap().to_f.is_some()
        || data.as_ref().unwrap().to_upwards.is_some()
    {
        return false;
    }
    true
}

#[derive(Serialize)]
pub struct DataFile<'a> {
    pub data: Vec<KbParsedEntry>,
    pub name: &'a str,
    // When `Some(false)`, the page opts out of following redirects: if the URL
    // redirects elsewhere (e.g. EOL MySQL 5.7 docs redirect to the current
    // version) the existing data is kept instead of being overwritten. Absent
    // means the default (redirects are followed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirects: Option<bool>,
    pub url: &'a str,
}
