//! Preparations are classified by what they are for, not by their ingredients.

/// The function of a mixture or formulated product that a chapter 38 heading
/// names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PreparationFunction {
    /// Organic composite solvent, thinner or paint remover.
    Solvent,
    Antifreeze,
    BrakeFluid,
    /// Insecticide, herbicide, fungicide, disinfectant and the like.
    PesticideOrDisinfectant,
    Catalyst,
    DiagnosticReagent,
    /// Pickling preparation, soldering or welding flux.
    MetalTreatment,
    FuelOrOilAdditive,
    Graphite,
    ActivatedCarbon,
    /// Finishing agent, dye carrier or mordant.
    FinishingAgent,
    /// Rubber accelerator, or a plasticiser or stabiliser for rubber or
    /// plastics.
    RubberOrPlasticsAdditive,
    FireExtinguisherCharge,
    RefractoryCement,
    CultureMedium,
    /// Industrial fatty acid or fatty alcohol.
    IndustrialFattyAcidOrAlcohol,
    Biodiesel,
    Insecticide,
    Fungicide,
    Herbicide,
    Disinfectant,
    /// Catalyst on a support with nickel as the active substance.
    NickelCatalyst,
    /// Catalyst on a support with a precious metal as the active substance.
    PreciousMetalCatalyst,
    /// Catalyst on a support with another active substance.
    SupportedCatalyst,
    /// Catalyst or reaction initiator without a support.
    UnsupportedCatalyst,
    /// Prepared binder for foundry moulds or cores.
    FoundryBinder,
    /// Mortar or concrete that is not refractory.
    MortarOrConcrete,
    /// Surface-active agent, washing or cleaning preparation (34.02).
    SurfaceActiveOrCleaning,
    /// Lubricant, cutting oil, anti-rust or mould release preparation (34.03).
    Lubricant,
    /// Artificial or prepared wax (34.04).
    Wax,
    /// Polish or cream for leather, furniture, floors, cars or metal (34.05).
    Polish,
    /// Polymer, resin or silicone in primary form (chapter 39).
    Polymer,
    /// Every other heading, in any chapter, has been ruled out.
    Residual,
    /// None of the above. Many chapters have to be ruled out first.
    Other,
}

impl PreparationFunction {
    /// The heading, or the subheading where the function settles it.
    pub(crate) fn code(self) -> Option<&'static str> {
        Some(match self {
            Self::Solvent => "3814",
            Self::Antifreeze => "3820",
            Self::BrakeFluid => "3819",
            Self::PesticideOrDisinfectant => "3808",
            Self::Catalyst => "3815",
            Self::DiagnosticReagent => "3822",
            Self::MetalTreatment => "3810",
            Self::FuelOrOilAdditive => "3811",
            Self::Graphite => "3801",
            Self::ActivatedCarbon => "3802",
            Self::FinishingAgent => "3809",
            Self::RubberOrPlasticsAdditive => "3812",
            Self::FireExtinguisherCharge => "3813",
            Self::RefractoryCement => "3816",
            Self::CultureMedium => "3821",
            Self::IndustrialFattyAcidOrAlcohol => "3823",
            Self::Biodiesel => "3826",
            Self::Insecticide => "380891",
            Self::Fungicide => "380892",
            Self::Herbicide => "380893",
            Self::Disinfectant => "380894",
            Self::NickelCatalyst => "381511",
            Self::PreciousMetalCatalyst => "381512",
            Self::SupportedCatalyst => "381519",
            Self::UnsupportedCatalyst => "381590",
            Self::FoundryBinder => "382410",
            Self::MortarOrConcrete => "382450",
            Self::Residual => "3824",
            Self::SurfaceActiveOrCleaning
            | Self::Lubricant
            | Self::Wax
            | Self::Polish
            | Self::Polymer
            | Self::Other => return None,
        })
    }

    /// Where goods with this function belong, when that is a chapter the tables
    /// do not hold.
    pub(crate) fn elsewhere(self) -> Option<&'static str> {
        Some(match self {
            Self::SurfaceActiveOrCleaning => "heading 34.02 (soap is 34.01)",
            Self::Lubricant => "heading 34.03 (petroleum oils of 70 % or more are 27.10)",
            Self::Wax => "heading 34.04",
            Self::Polish => "heading 34.05",
            Self::Polymer => "chapter 39",
            _ => return None,
        })
    }

    /// Headings that take only the prepared product, so that a raw material or
    /// another form of it is left to the residual heading 38.24.
    pub(crate) fn residual_alternative(self) -> Option<&'static str> {
        matches!(self, Self::Antifreeze | Self::CultureMedium).then_some("3824")
    }

    /// What still has to be checked before the code is used.
    pub(crate) fn caution(self) -> &'static str {
        match self {
            Self::Insecticide | Self::Fungicide | Self::Herbicide | Self::Disinfectant => {
                "goods with a substance listed in the subheading notes go to 3808.52 to 3808.69"
            }
            Self::Residual => "3824 is residual: this relies on the other headings being ruled out",
            _ => "check that no more specific heading applies",
        }
    }
}
