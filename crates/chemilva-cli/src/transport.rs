use chemilva_transport::jp_road::check_json;
use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct Options {
    /// Load JSON, or - for stdin. Quantities are decimal strings.
    input: PathBuf,
}

pub fn run(o: Options) -> Result<(), String> {
    let out = check_json(&crate::read_argument(&o.input)?).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    crate::write_output(
        None,
        &serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?,
    )
}
