//! Display labels in Japanese, English, Simplified and Traditional Chinese and
//! Korean. They are translations for reading, not official legal wording; the
//! legal names in results stay as the source publishes them.

use crate::registry::{self, Law};
use crate::{Lang, Status};

type Table = [&'static str; 5];

#[rustfmt::skip]
const LABELS: &[(&str, Table)] = &[
    ("jp_prtr", ["化管法（PRTR・SDS制度）", "PRTR Act (Japan)", "化管法（日本PRTR法）", "化管法（日本PRTR法）", "화관법（일본 PRTR법）"]),
    ("jp_ishl", ["安衛法 ラベル・SDS対象物質", "ISHL label and SDS notification substances (Japan)", "劳动安全卫生法 标签及SDS对象物质（日本）", "勞動安全衛生法 標示及SDS對象物質（日本）", "산업안전보건법 라벨·SDS 대상물질（일본）"]),
    ("jp_ishl_exposure_limit", ["安衛法 濃度基準値設定物質", "ISHL concentration standard substances (Japan)", "劳动安全卫生法 浓度基准值物质（日本）", "勞動安全衛生法 濃度基準值物質（日本）", "산업안전보건법 농도기준값 설정물질（일본）"]),
    ("jp_ishl_carcinogen", ["安衛法 がん原性物質（記録30年保存）", "ISHL carcinogens with 30-year records (Japan)", "劳动安全卫生法 致癌物质（记录保存30年）（日本）", "勞動安全衛生法 致癌物質（紀錄保存30年）（日本）", "산업안전보건법 발암성물질（기록 30년 보존）（일본）"]),
    ("jp_ishl_skin", ["安衛法 皮膚等障害化学物質", "ISHL skin-hazardous chemicals (Japan)", "劳动安全卫生法 皮肤等危害化学物质（日本）", "勞動安全衛生法 皮膚等危害化學物質（日本）", "산업안전보건법 피부 등 장해 화학물질（일본）"]),
    ("jp_pdscl", ["毒物及び劇物取締法", "Poisonous and Deleterious Substances Control Act (Japan)", "毒物及剧物取缔法（日本）", "毒物及劇物取締法（日本）", "독물 및 극물 단속법（일본）"]),
    ("jp_cscl", ["化審法", "Chemical Substances Control Law (Japan)", "化学物质审查法（日本）", "化學物質審查法（日本）", "화심법（일본）"]),
    ("eu_reach", ["REACH規則（EU）", "REACH Regulation (EU)", "REACH法规（欧盟）", "REACH法規（歐盟）", "REACH 규정（EU）"]),
    ("eu_clp", ["CLP規則（EU）", "CLP Regulation (EU)", "CLP法规（欧盟）", "CLP法規（歐盟）", "CLP 규정（EU）"]),
    ("us_tsca", ["有害物質規制法 TSCA（米国）", "Toxic Substances Control Act (US)", "有毒物质控制法TSCA（美国）", "有毒物質控制法TSCA（美國）", "유해물질규제법 TSCA（미국）"]),
    ("cn_iecsc", ["現有化学物質名録 IECSC（中国）", "Inventory of Existing Chemical Substances (China)", "中国现有化学物质名录", "中國現有化學物質名錄", "기존화학물질목록 IECSC（중국）"]),
    ("cn_hazchem", ["危険化学品目録（中国）", "Catalogue of Hazardous Chemicals (China)", "中国危险化学品目录", "中國危險化學品目錄", "위험화학품목록（중국）"]),
    ("kr_kreach", ["化評法 K-REACH（韓国）", "K-REACH (Korea)", "化学物质注册评估法K-REACH（韩国）", "化學物質註冊評估法K-REACH（韓國）", "화학물질의 등록 및 평가 등에 관한 법률（K-REACH）"]),
    ("applicable", ["該当する", "Applicable", "适用", "適用", "해당"]),
    ("not_applicable", ["該当しない", "Not applicable", "不适用", "不適用", "해당 없음"]),
    ("needs_review", ["要確認", "Needs review", "需要复核", "需要複核", "검토 필요"]),
    ("insufficient_information", ["情報不足", "Insufficient information", "信息不足", "資訊不足", "정보 부족"]),
    ("source_list_match", ["出典の一覧に一致", "Found in the source list", "在来源清单中找到", "在來源清單中找到", "출처 목록에 있음"]),
    ("conditions_not_evaluated", ["適用条件は未評価", "Conditions not evaluated", "适用条件尚未评估", "適用條件尚未評估", "적용 조건 미평가"]),
    ("not_in_source_list", ["出典の一覧にない（非該当を意味しない）", "Not in the source list (not a clearance)", "来源清单中未列出（不代表不适用）", "來源清單中未列出（不代表不適用）", "출처 목록에 없음（비해당을 의미하지 않음）"]),
    ("ambiguous_name", ["名称の候補が複数", "Ambiguous name", "名称对应多个候选", "名稱對應多個候選", "이름 후보가 여러 개"]),
    ("outside_snapshot_period", ["確認済みの期間外", "Outside the verified period", "超出已核实期间", "超出已核實期間", "확인된 기간 밖"]),
    ("unsupported_jurisdiction", ["対象外の法域", "Unsupported jurisdiction", "不支持的法域", "不支援的法域", "지원하지 않는 관할"]),
    ("no_source_for_law", ["この法令の出典がない", "No source for this law", "没有该法规的来源", "沒有該法規的來源", "이 법령의 출처 없음"]),
    ("not_effective_on_date", ["指定日には未適用または終了", "Not in effect on the date", "在指定日期未生效", "在指定日期未生效", "지정일에 시행 전 또는 종료"]),
    ("multiple_candidates", ["候補が複数", "Multiple candidates", "存在多个候选", "存在多個候選", "후보가 여러 개"]),
    ("conflicting_sources", ["出典の間で食い違い", "Sources disagree", "来源之间不一致", "來源之間不一致", "출처 간 불일치"]),
];

/// The label of a law, status or reason code such as `jp_ishl_skin` or
/// `needs_review`. Unknown codes return `None`.
pub fn label(code: &str, lang: Lang) -> Option<&'static str> {
    LABELS
        .iter()
        .find(|(k, _)| *k == code)
        .map(|(_, table)| lang.pick(table))
}

fn wire<T: serde::Serialize>(value: &T) -> Option<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => Some(s),
        _ => None,
    }
}

fn of<T: serde::Serialize>(value: &T, lang: Lang) -> &'static str {
    // Every variant has a row; the test below holds this.
    wire(value)
        .and_then(|code| label(&code, lang))
        .unwrap_or("")
}

impl Law {
    pub fn label(self, lang: Lang) -> &'static str {
        of(&self, lang)
    }
}

impl Status {
    pub fn label(self, lang: Lang) -> &'static str {
        of(&self, lang)
    }
}

impl crate::Reason {
    pub fn label(self, lang: Lang) -> &'static str {
        of(&self, lang)
    }
}

impl registry::Reason {
    pub fn label(self, lang: Lang) -> &'static str {
        of(&self, lang)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Reason as V1;
    use registry::Reason as V2;

    #[test]
    fn every_law_status_and_reason_has_a_label_in_every_language() {
        let laws = [
            Law::JpPrtr,
            Law::JpIshl,
            Law::JpIshlExposureLimit,
            Law::JpIshlCarcinogen,
            Law::JpIshlSkin,
            Law::JpPdscl,
            Law::JpCscl,
            Law::EuReach,
            Law::EuClp,
            Law::UsTsca,
            Law::CnIecsc,
            Law::CnHazchem,
            Law::KrKreach,
        ];
        let statuses = [
            Status::Applicable,
            Status::NotApplicable,
            Status::NeedsReview,
            Status::InsufficientInformation,
        ];
        let v1 = [
            V1::SourceListMatch,
            V1::ConditionsNotEvaluated,
            V1::NotInSourceList,
            V1::AmbiguousName,
            V1::OutsideSnapshotPeriod,
            V1::UnsupportedJurisdiction,
        ];
        let v2 = [
            V2::SourceListMatch,
            V2::ConditionsNotEvaluated,
            V2::NotInSourceList,
            V2::OutsideSnapshotPeriod,
            V2::NoSourceForLaw,
            V2::NotEffectiveOnDate,
            V2::MultipleCandidates,
            V2::ConflictingSources,
        ];
        for lang in Lang::ALL {
            assert!(laws.iter().all(|v| !v.label(lang).is_empty()));
            assert!(statuses.iter().all(|v| !v.label(lang).is_empty()));
            assert!(v1.iter().all(|v| !v.label(lang).is_empty()));
            assert!(v2.iter().all(|v| !v.label(lang).is_empty()));
        }
        assert_eq!(label("needs_review", Lang::Ja), Some("要確認"));
        assert_eq!(label("nope", Lang::En), None);
    }
}
