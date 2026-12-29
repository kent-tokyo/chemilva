use chemilva_transport::{jp_air, jp_road, jp_ship, us49};
use clap::{Args, ValueEnum};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Rules {
    /// Japan, Fire Service Act road carriage: the input is a load.
    JpRoad,
    /// Japan, the air list of dangerous goods: the input is a request with an
    /// `op`.
    JpAir,
    /// Japan, the sea list of dangerous goods: the input is a request with an
    /// `op`.
    JpShip,
    /// United States, 49 CFR: the input is a request with an `op`.
    Us49,
}

#[derive(Args, Debug)]
pub struct Options {
    /// JSON input, or - for stdin.
    input: PathBuf,
    /// Rule set to apply.
    #[arg(long, value_enum, default_value = "jp-road")]
    rules: Rules,
}

pub fn run(o: Options) -> Result<(), String> {
    let input = crate::read_argument(&o.input)?;
    let out = match o.rules {
        Rules::JpRoad => jp_road::check_json(&input),
        Rules::JpAir => jp_air::answer_json(&input),
        Rules::JpShip => jp_ship::answer_json(&input),
        Rules::Us49 => us49::answer_json(&input),
    }
    .map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    crate::write_output(
        None,
        &serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?,
    )
}
