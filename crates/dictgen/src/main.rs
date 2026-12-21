//! `dictgen`: builds the data of the language packs and measures how well they work.
//!
//! ```text
//! dictgen literary --code ru --name Russian --freq ru_full.txt --out LiteraryLanguages\ru
//!                  --license CC-BY-SA-4.0 --sources FrequencyWords-2018:ru [--min-count 30] ...
//! dictgen eval --packs LiteraryLanguages --freq en=en_full.txt,ru=ru_full.txt [--check]
//! ```

mod eval;
mod eval_programming;
mod list;
mod literary;
mod mcp;
mod programming;

use std::collections::HashMap;
use std::process::ExitCode;

/// `--key value` pairs and `--flag`s after the command name.
pub struct Args {
    values: HashMap<String, String>,
}

impl Args {
    pub fn parse(args: &[String]) -> Result<Args, String> {
        let mut values = HashMap::new();
        let mut i = 0;
        while i < args.len() {
            let Some(key) = args[i].strip_prefix("--") else {
                return Err(format!("unexpected argument '{}'", args[i]));
            };
            match args.get(i + 1).filter(|v| !v.starts_with("--")) {
                Some(value) => {
                    values.insert(key.to_string(), value.clone());
                    i += 2;
                }
                None => {
                    values.insert(key.to_string(), String::new());
                    i += 1;
                }
            }
        }
        Ok(Args { values })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn required(&self, key: &str) -> Result<&str, String> {
        self.get(key).filter(|v| !v.is_empty()).ok_or_else(|| format!("--{key} is required"))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub fn number<T: std::str::FromStr>(&self, key: &str, default: T) -> Result<T, String> {
        match self.get(key) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| format!("--{key} is not a number: '{v}'")),
        }
    }
}

/// A data file of a published pack stays small enough for git (a limit of the specification).
pub const MAX_PUBLISHED_BYTES: usize = 5 * 1024 * 1024;

pub fn check_size(file: &str, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_PUBLISHED_BYTES {
        return Err(format!("{file} is {} bytes: more than {MAX_PUBLISHED_BYTES}, raise --min-count", bytes.len()));
    }
    Ok(())
}

const USAGE: &str = "\
usage:
  dictgen literary --code <code> --name <name> --freq <word-count list> --out <folder>
                   --license <license> --sources <sources> [--alphabet <letters>] [--match <prefix>]
                   [--min-count N] [--max-words N] [--min-len N] [--switch-margin N] [--dict-margin N] [--max-cost N]
                   [--forbidden <bigrams,...>] [--unique <letters>] [--exceptions <file>] [--fold-yo] [--apostrophe]
  dictgen programming --code <id> --name <name> --seed <seed.txt> --out <folder> --license <license>
                      --sources <sources> [--bsl <folder with .bsl>] [--min-groups N] [--min-count N]
                      [--project-depth N] [--cluster-overlap F] [--latin-segments <list>] [--platform <dump.json>]
  dictgen programming --local --bsl <folder with your .bsl> --out <pack folder>/local [--min-count N]
  dictgen mcp-dump --config <.mcp.json> --out <dump.json> [--server <name>] [--prefix-depth 1|2] [--max-calls N]
  dictgen eval-programming --packs <ProgrammingLanguages folder> [--code <id>] [--seed <seed.txt>]
                           [--bsl <folder with .bsl>] [--sample N] [--prose <code=word-count list,...>] [--check]
  dictgen list --pack <pack folder> [--limit N] [--prefix <text>] [--flags keyword,directive,...]
  dictgen eval --packs <LiteraryLanguages folder> --freq <code=file,code=file,...>
               [--sample N] [--head-rank N] [--switch-margin N] [--dict-margin N] [--max-cost N] [--check]";

fn run() -> Result<(), String> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = argv.first() else { return Err(USAGE.into()) };
    let args = Args::parse(&argv[1..])?;
    match command.as_str() {
        "literary" => literary::run(&args),
        "eval" => eval::run(&args),
        "programming" => programming::run(&args),
        "list" => list::run(&args),
        "mcp-dump" => mcp::run(&args),
        "eval-programming" => eval_programming::run(&args),
        other => Err(format!("unknown command '{other}'\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
