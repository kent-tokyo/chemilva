use clap::Args;

#[derive(Args, Debug)]
pub struct Options {
    /// The structure to compare with the definitions.
    #[arg(long)]
    smiles: String,
}

pub fn run(o: Options) -> Result<(), String> {
    let report = chemilva_regulatory::pfas_screen(Some(&o.smiles)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    crate::write_output(None, &text)
}
