// Test modules are mostly large literal fixtures/assertions; relax the style
// lints there while keeping production code strict.
#![cfg_attr(test, allow(clippy::all, clippy::pedantic, clippy::nursery))]

pub mod aurora_mysql;
pub mod check_variables;
pub mod cleaner;
pub mod data;
pub mod extract;
pub mod find_missing_data;
pub mod mariadb;
pub mod mysql;
pub mod variables_diff;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)] // requires `derive` feature
#[command(name = "mariadb-mysql-kbs")]
#[command(
    author,
    about = "MariaDB MySQL KBs",
    long_about = "MariaDB MySQL KBs program to extract data from sources"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    #[command(args_conflicts_with_subcommands = true, about = "Extract the data")]
    Extract {
        #[arg(
            long,
            require_equals = true,
            num_args = 1,
            value_name = "dataset",
            default_value_t = ExtractCommands::All,
            default_missing_value = "all",
            help = "The dataset to import",
            value_enum
        )]
        dataset: ExtractCommands,
    },
    #[command(about = "Fetch a URL and print the raw HTTP response (code, version, headers, body)")]
    Fetch {
        #[arg(value_name = "url", help = "The URL to fetch and dump")]
        url: String,
    },
    #[command(args_conflicts_with_subcommands = true, about = "Find missing data")]
    FindMissingData {
        #[arg(
            long,
            require_equals = true,
            num_args = 1,
            value_name = "source",
            default_value_t = ExtractCommands::All,
            default_missing_value = "all",
            help = "The source to check",
            value_enum
        )]
        source: ExtractCommands,
    },
    #[command(
        about = "Start MySQL/MariaDB Docker containers to find variables missing from the data",
        long_about = "Discover available versions from the Docker Hub registry API, run each \
                      selected major.minor container, query SHOW GLOBAL VARIABLES/STATUS and \
                      report the names absent from data/variables/."
    )]
    CheckServerVariables {
        #[arg(long, value_enum, default_value_t = CheckFamily::All, help = "Server family to check")]
        family: CheckFamily,
        #[arg(long, help = "Only the newest minor of each major version")]
        latest_per_major: bool,
        #[arg(
            long,
            value_name = "LIST",
            value_delimiter = ',',
            help = "Comma-separated minor versions to check (e.g. 8.0,8.4,11.4)"
        )]
        versions: Vec<String>,
        #[arg(long, default_value_t = 180, help = "Seconds to wait for each server to be ready")]
        timeout: u64,
        #[arg(long, help = "Keep pulled images after checking")]
        keep_images: bool,
        #[arg(long, value_name = "FILE", help = "Write a full JSON report to this file")]
        output: Option<String>,
    },
    #[command(
        about = "Summarise variables added/removed between two revisions of the dist files",
        long_about = "Diff the variable names in a distributed dist file (default dist/merged-slim.json) \
                      between the last git tag and the working tree (or --from/--to), annotating each \
                      with its family (mysql / mariadb / both / aurora)."
    )]
    VariablesDiff {
        #[arg(long, help = "Base revision (default: last git tag)")]
        from: Option<String>,
        #[arg(long, help = "Target revision (default: working tree)")]
        to: Option<String>,
        #[arg(
            long,
            default_value = variables_diff::DEFAULT_FILE,
            help = "dist file to diff"
        )]
        file: String,
        #[arg(long, default_value_t = 40, help = "max names to print per section")]
        limit: usize,
        #[arg(long, help = "emit JSON instead of text")]
        json: bool,
        #[arg(long, help = "exit 2 when variables were removed (CI guard)")]
        fail_on_removed: bool,
    },
}

#[derive(ValueEnum, Copy, Clone, Debug, PartialEq, Eq)]
enum ExtractCommands {
    All,
    Mysql,
    AuroraMysql,
    Mariadb,
}

#[derive(ValueEnum, Copy, Clone, Debug)]
enum CheckFamily {
    All,
    Mysql,
    Mariadb,
}

fn main() {
    let args = Cli::parse();

    match args.command {
        Commands::Extract { dataset } => match dataset {
            ExtractCommands::All => {
                extract::extract(extract::ExtractionPreference::All);
            }
            ExtractCommands::Mysql => {
                extract::extract(extract::ExtractionPreference::MySQL);
            }
            ExtractCommands::AuroraMysql => {
                extract::extract(extract::ExtractionPreference::AuroraMySQL);
            }
            ExtractCommands::Mariadb => {
                extract::extract(extract::ExtractionPreference::MariaDB);
            }
        },
        Commands::Fetch { url } => {
            extract::debug_url(&url);
        }
        Commands::FindMissingData { source } => match source {
            ExtractCommands::All => {
                find_missing_data::run(extract::ExtractionPreference::All);
            }
            ExtractCommands::Mysql => {
                find_missing_data::run(extract::ExtractionPreference::MySQL);
            }
            ExtractCommands::AuroraMysql => {
                find_missing_data::run(extract::ExtractionPreference::AuroraMySQL);
            }
            ExtractCommands::Mariadb => {
                find_missing_data::run(extract::ExtractionPreference::MariaDB);
            }
        },
        Commands::CheckServerVariables {
            family,
            latest_per_major,
            versions,
            timeout,
            keep_images,
            output,
        } => {
            let family = match family {
                CheckFamily::All => check_variables::Family::All,
                CheckFamily::Mysql => check_variables::Family::MySql,
                CheckFamily::Mariadb => check_variables::Family::MariaDB,
            };
            check_variables::run(
                family,
                check_variables::Options {
                    latest_per_major,
                    versions,
                    timeout,
                    keep_images,
                    output,
                },
            );
        }
        Commands::VariablesDiff {
            from,
            to,
            file,
            limit,
            json,
            fail_on_removed,
        } => {
            variables_diff::run(variables_diff::Options {
                from,
                to,
                file,
                limit,
                json,
                fail_on_removed,
            });
        }
    }
}
