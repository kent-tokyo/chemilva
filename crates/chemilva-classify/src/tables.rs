//! Numeric limits of Regulation (EC) No 1272/2008, Annex I (consolidated text
//! of 2025-09-01, CELEX 02008R1272-20250901). Provision numbers are in the
//! comments. Only the numbers are reproduced, not the text.
use crate::Route;

pub(crate) const BOOK: &str = "Regulation (EC) No 1272/2008, Annex I (consolidated 2025-09-01)";
pub(crate) const BOOK_JIS: &str = "JIS Z 7252:2019 (GHS Rev.6), numbers checked against NITE-Gmiccs classification logic Ver.2.0 (2022-03-31)";

/// Category 5 conversion values (JIS Table 3.5.10, GHS Table 3.1.2). CLP has no
/// category 5, so only the JIS rule book uses them.
pub(crate) fn ate_conversion_cat5(route: Route) -> f64 {
    match route {
        Route::Oral | Route::Dermal => 2500.0,
        Route::Gas => 25000.0,
        Route::Vapour => 25.0,
        Route::DustMist => 6.25,
    }
}

/// Upper bound of categories 1 to 4, Table 3.1.1.
pub(crate) fn ate_limits(route: Route) -> [f64; 4] {
    match route {
        Route::Oral => [5.0, 50.0, 300.0, 2000.0],
        Route::Dermal => [50.0, 200.0, 1000.0, 2000.0],
        Route::Gas => [100.0, 500.0, 2500.0, 20000.0],
        Route::Vapour => [0.5, 2.0, 10.0, 20.0],
        Route::DustMist => [0.05, 0.5, 1.0, 5.0],
    }
}

/// Converted point estimates for categories 1 to 4, Table 3.1.2.
pub(crate) fn ate_conversion(route: Route) -> [f64; 4] {
    match route {
        Route::Oral => [0.5, 5.0, 100.0, 500.0],
        Route::Dermal => [5.0, 50.0, 300.0, 1100.0],
        Route::Gas => [10.0, 100.0, 700.0, 4500.0],
        Route::Vapour => [0.05, 0.5, 3.0, 11.0],
        Route::DustMist => [0.005, 0.05, 0.5, 1.5],
    }
}

pub(crate) const ROUTES: [(Route, &str); 5] = [
    (Route::Oral, "acute_toxicity_oral"),
    (Route::Dermal, "acute_toxicity_dermal"),
    (Route::Gas, "acute_toxicity_inhalation_gas"),
    (Route::Vapour, "acute_toxicity_inhalation_vapour"),
    (Route::DustMist, "acute_toxicity_inhalation_dust_mist"),
];

/// Physical hazards: classified by test, not from ingredients (Part 2).
pub(crate) const PHYSICAL: [&str; 17] = [
    "explosives",
    "flammable_gas",
    "aerosol",
    "oxidizing_gas",
    "gas_under_pressure",
    "flammable_liquid",
    "flammable_solid",
    "self_reactive",
    "pyrophoric_liquid",
    "pyrophoric_solid",
    "self_heating",
    "water_reactive",
    "oxidizing_liquid",
    "oxidizing_solid",
    "organic_peroxide",
    "metal_corrosive",
    "desensitized_explosive",
];
