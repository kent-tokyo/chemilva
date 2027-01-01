use chemilva_classify::{RuleBook, classify_explained_json, classify_json};
use clap::{Args, ValueEnum};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Book {
    Clp,
    Jis,
}

#[derive(Args, Debug)]
pub struct Options {
    /// Mixture JSON, or - for stdin. Decimal percent values are strings.
    input: PathBuf,
    /// Rule set to apply.
    #[arg(long, value_enum, default_value = "clp")]
    rule_book: Book,
    /// For a result held because the concentration ranges reach different
    /// results, say which ingredient settles it and where the result changes.
    #[arg(long)]
    explain: bool,
}

pub fn run(o: Options) -> Result<(), String> {
    let book = match o.rule_book {
        Book::Clp => RuleBook::Clp,
        Book::Jis => RuleBook::Jis,
    };
    let input = crate::read_argument(&o.input)?;
    let out = if o.explain {
        classify_explained_json(&input, book)
    } else {
        classify_json(&input, book)
    }
    .map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    crate::write_output(
        None,
        &serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?,
    )
}
