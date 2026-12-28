//! Endpoint names as published by GHS, JIS and national adoptions. The first
//! Japanese spelling of each row is the NITE one.

pub(crate) const ENDPOINTS: [(&str, &[&str]); 35] = [
    (
        "explosives",
        &["爆発物", "Explosives", "爆炸物", "폭발성 물질"],
    ),
    (
        "flammable_gas",
        &[
            "可燃性ガス",
            "Flammable gases",
            "Flammable gas",
            "易燃气体",
            "인화성 가스",
            "易燃氣體",
        ],
    ),
    (
        "aerosol",
        &[
            "エアゾール",
            "Aerosols",
            "Aerosol",
            "气溶胶",
            "에어로졸",
            "氣膠",
        ],
    ),
    (
        "oxidizing_gas",
        &[
            "酸化性ガス",
            "Oxidizing gases",
            "Oxidising gases",
            "Oxidizing gas",
            "氧化性气体",
            "산화성 가스",
            "氧化性氣體",
        ],
    ),
    (
        "gas_under_pressure",
        &[
            "高圧ガス",
            "Gases under pressure",
            "Gas under pressure",
            "高压气体",
            "加压气体",
            "고압가스",
            "加壓氣體",
        ],
    ),
    (
        "flammable_liquid",
        &[
            "引火性液体",
            "Flammable liquids",
            "Flammable liquid",
            "易燃液体",
            "인화성 액체",
            "易燃液體",
        ],
    ),
    (
        "flammable_solid",
        &[
            "可燃性固体",
            "Flammable solids",
            "Flammable solid",
            "易燃固体",
            "인화성 고체",
            "易燃固體",
        ],
    ),
    (
        "self_reactive",
        &[
            "自己反応性化学品",
            "Self-reactive substances and mixtures",
            "自反应物质和混合物",
            "자기반응성 물질 및 혼합물",
            "自反應物質",
        ],
    ),
    (
        "pyrophoric_liquid",
        &[
            "自然発火性液体",
            "Pyrophoric liquids",
            "自燃液体",
            "发火液体",
            "자연발화성 액체",
            "發火性液體",
        ],
    ),
    (
        "pyrophoric_solid",
        &[
            "自然発火性固体",
            "Pyrophoric solids",
            "自燃固体",
            "发火固体",
            "자연발화성 고체",
            "發火性固體",
        ],
    ),
    (
        "self_heating",
        &[
            "自己発熱性化学品",
            "Self-heating substances and mixtures",
            "自热物质和混合物",
            "자기발열성 물질 및 혼합물",
            "自熱物質",
        ],
    ),
    (
        "water_reactive",
        &[
            "水反応可燃性化学品",
            "Substances and mixtures which, in contact with water, emit flammable gases",
            "遇水放出易燃气体的物质和混合物",
            "물반응성 물질 및 혼합물",
            "禁水性物質",
        ],
    ),
    (
        "oxidizing_liquid",
        &[
            "酸化性液体",
            "Oxidizing liquids",
            "Oxidising liquids",
            "氧化性液体",
            "산화성 액체",
            "氧化性液體",
        ],
    ),
    (
        "oxidizing_solid",
        &[
            "酸化性固体",
            "Oxidizing solids",
            "Oxidising solids",
            "氧化性固体",
            "산화성 고체",
            "氧化性固體",
        ],
    ),
    (
        "organic_peroxide",
        &[
            "有機過酸化物",
            "Organic peroxides",
            "有机过氧化物",
            "유기과산화물",
            "有機過氧化物",
        ],
    ),
    (
        "metal_corrosive",
        &[
            "金属腐食性化学品",
            "Corrosive to metals",
            "Substances and mixtures corrosive to metals",
            "金属腐蚀物",
            "금속부식성 물질",
            "金屬腐蝕物",
        ],
    ),
    (
        "desensitized_explosive",
        &[
            "鈍性化爆発物",
            "Desensitized explosives",
            "Desensitised explosives",
            "退敏爆炸物",
            "둔감화된 폭발성 물질",
            "減敏爆炸物",
        ],
    ),
    (
        "acute_toxicity_oral",
        &[
            "急性毒性（経口）",
            "Acute toxicity (oral)",
            "Acute toxicity - oral",
            "急性毒性-经口",
            "급성 독성(경구)",
            "急毒性物質（吞食）",
        ],
    ),
    (
        "acute_toxicity_dermal",
        &[
            "急性毒性（経皮）",
            "Acute toxicity (dermal)",
            "Acute toxicity - dermal",
            "急性毒性-经皮",
            "급성 독성(경피)",
            "急毒性物質（皮膚）",
        ],
    ),
    (
        "acute_toxicity_inhalation_gas",
        &[
            "急性毒性（吸入：ガス）",
            "Acute toxicity (inhalation: gas)",
            "急性毒性-吸入(气体)",
            "급성 독성(흡입: 가스)",
            "急毒性物質（吸入：氣體）",
        ],
    ),
    (
        "acute_toxicity_inhalation_vapour",
        &[
            "急性毒性（吸入：蒸気）",
            "Acute toxicity (inhalation: vapour)",
            "Acute toxicity (inhalation: vapor)",
            "急性毒性-吸入(蒸气)",
            "급성 독성(흡입: 증기)",
            "急毒性物質（吸入：蒸氣）",
        ],
    ),
    (
        "acute_toxicity_inhalation_dust_mist",
        &[
            "急性毒性（吸入：粉塵、ミスト）",
            "Acute toxicity (inhalation: dust and mist)",
            "急性毒性-吸入(粉尘和雾)",
            "급성 독성(흡입: 분진/미스트)",
            "急毒性物質（吸入：粉塵及霧滴）",
        ],
    ),
    (
        "skin_corrosion_irritation",
        &[
            "皮膚腐食性／刺激性",
            "Skin corrosion/irritation",
            "皮肤腐蚀/刺激",
            "피부 부식성/자극성",
            "腐蝕／刺激皮膚物質",
        ],
    ),
    (
        "serious_eye_damage_irritation",
        &[
            "眼に対する重篤な損傷性／眼刺激性",
            "Serious eye damage/eye irritation",
            "严重眼损伤/眼刺激",
            "심한 눈 손상성/자극성",
            "嚴重損傷／刺激眼睛物質",
        ],
    ),
    (
        "respiratory_sensitization",
        &[
            "呼吸器感作性",
            "Respiratory sensitization",
            "Respiratory sensitisation",
            "呼吸道致敏",
            "호흡기 과민성",
            "呼吸道過敏物質",
        ],
    ),
    (
        "skin_sensitization",
        &[
            "皮膚感作性",
            "Skin sensitization",
            "Skin sensitisation",
            "皮肤致敏",
            "피부 과민성",
            "皮膚過敏物質",
        ],
    ),
    (
        "germ_cell_mutagenicity",
        &[
            "生殖細胞変異原性",
            "Germ cell mutagenicity",
            "生殖细胞致突变性",
            "생식세포 변이원성",
            "生殖細胞致突變性物質",
        ],
    ),
    (
        "carcinogenicity",
        &[
            "発がん性",
            "Carcinogenicity",
            "致癌性",
            "발암성",
            "致癌物質",
        ],
    ),
    (
        "reproductive_toxicity",
        &[
            "生殖毒性",
            "Reproductive toxicity",
            "Toxic to reproduction",
            "생식독성",
            "生殖毒性物質",
        ],
    ),
    (
        "stot_single",
        &[
            "特定標的臓器毒性（単回暴露）",
            "特定標的臓器毒性（単回ばく露）",
            "Specific target organ toxicity - single exposure",
            "Specific target organ toxicity (single exposure)",
            "STOT SE",
            "特异性靶器官毒性-一次接触",
            "특정표적장기 독성(1회 노출)",
            "特定標的器官系統毒性物質－單一暴露",
        ],
    ),
    (
        "stot_repeated",
        &[
            "特定標的臓器毒性（反復暴露）",
            "特定標的臓器毒性（反復ばく露）",
            "Specific target organ toxicity - repeated exposure",
            "Specific target organ toxicity (repeated exposure)",
            "STOT RE",
            "特异性靶器官毒性-反复接触",
            "특정표적장기 독성(반복 노출)",
            "特定標的器官系統毒性物質－重複暴露",
        ],
    ),
    (
        "aspiration_hazard",
        &[
            "誤えん有害性",
            "吸引性呼吸器有害性",
            "Aspiration hazard",
            "吸入危害",
            "흡인 유해성",
            "吸入性危害物質",
        ],
    ),
    (
        "aquatic_acute",
        &[
            "水生環境有害性 短期（急性）",
            "水生環境有害性（急性）",
            "Hazardous to the aquatic environment - short-term (acute)",
            "Aquatic acute",
            "危害水生环境-急性危害",
            "급성 수생환경 유해성",
            "水環境之危害物質（急毒性）",
        ],
    ),
    (
        "aquatic_chronic",
        &[
            "水生環境有害性 長期（慢性）",
            "水生環境有害性（慢性）",
            "Hazardous to the aquatic environment - long-term (chronic)",
            "Aquatic chronic",
            "危害水生环境-长期危害",
            "만성 수생환경 유해성",
            "水環境之危害物質（慢毒性）",
        ],
    ),
    (
        "ozone_layer",
        &[
            "オゾン層への有害性",
            "Hazardous to the ozone layer",
            "危害臭氧层",
            "오존층 유해성",
            "臭氧層危害物質",
        ],
    ),
];

/// Display names per language, ordered as [`chemilva_core::Lang::ALL`].
pub(crate) const LABELS: [(&str, [&str; 5]); 35] = [
    (
        "explosives",
        [
            "爆発物",
            "Explosives",
            "爆炸物",
            "폭발성 물질",
            "폭발성 물질",
        ],
    ),
    (
        "flammable_gas",
        [
            "可燃性ガス",
            "Flammable gases",
            "易燃气体",
            "易燃氣體",
            "인화성 가스",
        ],
    ),
    (
        "aerosol",
        ["エアゾール", "Aerosols", "气溶胶", "氣膠", "에어로졸"],
    ),
    (
        "oxidizing_gas",
        [
            "酸化性ガス",
            "Oxidizing gases",
            "氧化性气体",
            "氧化性氣體",
            "산화성 가스",
        ],
    ),
    (
        "gas_under_pressure",
        [
            "高圧ガス",
            "Gases under pressure",
            "加压气体",
            "加壓氣體",
            "고압가스",
        ],
    ),
    (
        "flammable_liquid",
        [
            "引火性液体",
            "Flammable liquids",
            "易燃液体",
            "易燃液體",
            "인화성 액체",
        ],
    ),
    (
        "flammable_solid",
        [
            "可燃性固体",
            "Flammable solids",
            "易燃固体",
            "易燃固體",
            "인화성 고체",
        ],
    ),
    (
        "self_reactive",
        [
            "自己反応性化学品",
            "Self-reactive substances and mixtures",
            "自反应物质和混合物",
            "自反應物質",
            "자기반응성 물질 및 혼합물",
        ],
    ),
    (
        "pyrophoric_liquid",
        [
            "自然発火性液体",
            "Pyrophoric liquids",
            "自燃液体",
            "發火性液體",
            "자연발화성 액체",
        ],
    ),
    (
        "pyrophoric_solid",
        [
            "自然発火性固体",
            "Pyrophoric solids",
            "自燃固体",
            "發火性固體",
            "자연발화성 고체",
        ],
    ),
    (
        "self_heating",
        [
            "自己発熱性化学品",
            "Self-heating substances and mixtures",
            "自热物质和混合物",
            "自熱物質",
            "자기발열성 물질 및 혼합물",
        ],
    ),
    (
        "water_reactive",
        [
            "水反応可燃性化学品",
            "Substances and mixtures which, in contact with water, emit flammable gases",
            "遇水放出易燃气体的物质和混合物",
            "禁水性物質",
            "물반응성 물질 및 혼합물",
        ],
    ),
    (
        "oxidizing_liquid",
        [
            "酸化性液体",
            "Oxidizing liquids",
            "氧化性液体",
            "氧化性液體",
            "산화성 액체",
        ],
    ),
    (
        "oxidizing_solid",
        [
            "酸化性固体",
            "Oxidizing solids",
            "氧化性固体",
            "氧化性固體",
            "산화성 고체",
        ],
    ),
    (
        "organic_peroxide",
        [
            "有機過酸化物",
            "Organic peroxides",
            "有机过氧化物",
            "有機過氧化物",
            "유기과산화물",
        ],
    ),
    (
        "metal_corrosive",
        [
            "金属腐食性化学品",
            "Corrosive to metals",
            "金属腐蚀物",
            "金屬腐蝕物",
            "금속부식성 물질",
        ],
    ),
    (
        "desensitized_explosive",
        [
            "鈍性化爆発物",
            "Desensitized explosives",
            "退敏爆炸物",
            "減敏爆炸物",
            "둔감화된 폭발성 물질",
        ],
    ),
    (
        "acute_toxicity_oral",
        [
            "急性毒性（経口）",
            "Acute toxicity (oral)",
            "急性毒性-经口",
            "急毒性物質（吞食）",
            "급성 독성(경구)",
        ],
    ),
    (
        "acute_toxicity_dermal",
        [
            "急性毒性（経皮）",
            "Acute toxicity (dermal)",
            "急性毒性-经皮",
            "急毒性物質（皮膚）",
            "급성 독성(경피)",
        ],
    ),
    (
        "acute_toxicity_inhalation_gas",
        [
            "急性毒性（吸入：ガス）",
            "Acute toxicity (inhalation: gas)",
            "急性毒性-吸入(气体)",
            "急毒性物質（吸入：氣體）",
            "급성 독성(흡입: 가스)",
        ],
    ),
    (
        "acute_toxicity_inhalation_vapour",
        [
            "急性毒性（吸入：蒸気）",
            "Acute toxicity (inhalation: vapour)",
            "急性毒性-吸入(蒸气)",
            "急毒性物質（吸入：蒸氣）",
            "급성 독성(흡입: 증기)",
        ],
    ),
    (
        "acute_toxicity_inhalation_dust_mist",
        [
            "急性毒性（吸入：粉塵、ミスト）",
            "Acute toxicity (inhalation: dust and mist)",
            "急性毒性-吸入(粉尘和雾)",
            "急毒性物質（吸入：粉塵及霧滴）",
            "급성 독성(흡입: 분진/미스트)",
        ],
    ),
    (
        "skin_corrosion_irritation",
        [
            "皮膚腐食性／刺激性",
            "Skin corrosion/irritation",
            "皮肤腐蚀/刺激",
            "腐蝕／刺激皮膚物質",
            "피부 부식성/자극성",
        ],
    ),
    (
        "serious_eye_damage_irritation",
        [
            "眼に対する重篤な損傷性／眼刺激性",
            "Serious eye damage/eye irritation",
            "严重眼损伤/眼刺激",
            "嚴重損傷／刺激眼睛物質",
            "심한 눈 손상성/자극성",
        ],
    ),
    (
        "respiratory_sensitization",
        [
            "呼吸器感作性",
            "Respiratory sensitization",
            "呼吸道致敏",
            "呼吸道過敏物質",
            "호흡기 과민성",
        ],
    ),
    (
        "skin_sensitization",
        [
            "皮膚感作性",
            "Skin sensitization",
            "皮肤致敏",
            "皮膚過敏物質",
            "피부 과민성",
        ],
    ),
    (
        "germ_cell_mutagenicity",
        [
            "生殖細胞変異原性",
            "Germ cell mutagenicity",
            "生殖细胞致突变性",
            "生殖細胞致突變性物質",
            "생식세포 변이원성",
        ],
    ),
    (
        "carcinogenicity",
        [
            "発がん性",
            "Carcinogenicity",
            "致癌性",
            "致癌物質",
            "발암성",
        ],
    ),
    (
        "reproductive_toxicity",
        [
            "生殖毒性",
            "Reproductive toxicity",
            "生殖毒性",
            "生殖毒性物質",
            "생식독성",
        ],
    ),
    (
        "stot_single",
        [
            "特定標的臓器毒性（単回暴露）",
            "Specific target organ toxicity - single exposure",
            "特定標的臓器毒性（単回ばく露）",
            "特定標的器官系統毒性物質－單一暴露",
            "특정표적장기 독성(1회 노출)",
        ],
    ),
    (
        "stot_repeated",
        [
            "特定標的臓器毒性（反復暴露）",
            "Specific target organ toxicity - repeated exposure",
            "特定標的臓器毒性（反復ばく露）",
            "特定標的器官系統毒性物質－重複暴露",
            "특정표적장기 독성(반복 노출)",
        ],
    ),
    (
        "aspiration_hazard",
        [
            "誤えん有害性",
            "Aspiration hazard",
            "吸入危害",
            "吸入性危害物質",
            "흡인 유해성",
        ],
    ),
    (
        "aquatic_acute",
        [
            "水生環境有害性 短期（急性）",
            "Hazardous to the aquatic environment - short-term (acute)",
            "危害水生环境-急性危害",
            "水環境之危害物質（急毒性）",
            "급성 수생환경 유해성",
        ],
    ),
    (
        "aquatic_chronic",
        [
            "水生環境有害性 長期（慢性）",
            "Hazardous to the aquatic environment - long-term (chronic)",
            "危害水生环境-长期危害",
            "水環境之危害物質（慢毒性）",
            "만성 수생환경 유해성",
        ],
    ),
    (
        "ozone_layer",
        [
            "オゾン層への有害性",
            "Hazardous to the ozone layer",
            "危害臭氧层",
            "臭氧層危害物質",
            "오존층 유해성",
        ],
    ),
];
