//! Этапы типа тендера с критериями оценки и документами поставщика.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{FieldCode, FieldErrors};

/// Вид этапа. Каждый встречается в типе не больше одного раза.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StageKind {
    /// Допуск или отказ, без баллов.
    Qualification,
    /// Баллы экспертов.
    Technical,
    /// Баллы за цену и условия.
    Commercial,
    /// Переторжка: только новая цена, без документов, критериев и полей.
    Rebid,
}

impl StageKind {
    fn is_scored(self) -> bool {
        matches!(self, Self::Technical | Self::Commercial)
    }
}

/// Этап. Порядок в списке и есть порядок проведения.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StageSpec {
    pub kind: StageKind,
    /// Сколько дней идёт приём по умолчанию, от 1 до 365.
    days: i32,
    #[serde(default)]
    criteria: Vec<CriterionSpec>,
    /// Что прикладывает поставщик.
    #[serde(default)]
    documents: Vec<DocumentSpec>,
}

/// Критерий оценки. Сумма весов по всем этапам равна 100.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CriterionSpec {
    title: String,
    /// От 1 до 100.
    weight: i32,
    /// Балл считается по формуле цены, а не ставится экспертом. Один на тип, у коммерческого этапа.
    is_price: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DocumentSpec {
    title: String,
    required: bool,
}

pub const DAYS_MAX: i32 = 365;
pub const WEIGHT_TOTAL: i32 = 100;

impl StageSpec {
    pub fn trimmed(mut self) -> Self {
        for criterion in &mut self.criteria {
            criterion.title = criterion.title.trim().to_string();
        }
        for document in &mut self.documents {
            document.title = document.title.trim().to_string();
        }
        self
    }
}

/// Проверяет этапы. `path` это место списка в запросе: ошибка придёт как `путь.номер.свойство`.
pub fn check_stages(stages: &[StageSpec], path: &str, errors: &mut FieldErrors) {
    errors.require(!stages.is_empty(), path, FieldCode::NoStages);
    let mut seen = HashSet::new();
    for (index, stage) in stages.iter().enumerate() {
        let at = |name: &str| format!("{path}.{index}.{name}");
        let after_price = stage.kind != StageKind::Rebid || seen.contains(&StageKind::Commercial);
        errors.require(after_price, at("kind"), FieldCode::RebidOrder);
        errors.require(seen.insert(stage.kind), at("kind"), FieldCode::Duplicate);
        let days = (1..=DAYS_MAX).contains(&stage.days);
        errors.require(days, at("days"), FieldCode::DaysRange);

        let scored = stage.kind.is_scored() || stage.criteria.is_empty();
        errors.require(scored, at("criteria"), FieldCode::NotScored);
        check_criteria(stage, &at("criteria"), errors);

        let documents = stage.kind != StageKind::Rebid || stage.documents.is_empty();
        errors.require(documents, at("documents"), FieldCode::PriceOnly);
        let titles = stage.documents.iter().map(|d| d.title.as_str());
        check_titles(titles, &at("documents"), errors);
    }
    // Сумма широкая: вес до проверки может быть любым.
    let criteria = stages.iter().flat_map(|stage| &stage.criteria);
    let total: i64 = criteria.map(|c| i64::from(c.weight)).sum();
    errors.require(
        total == i64::from(WEIGHT_TOTAL),
        path,
        FieldCode::WeightTotal,
    );
}

fn check_criteria(stage: &StageSpec, path: &str, errors: &mut FieldErrors) {
    let mut has_price = false;
    for (index, criterion) in stage.criteria.iter().enumerate() {
        let weight = (1..=WEIGHT_TOTAL).contains(&criterion.weight);
        errors.require(
            weight,
            format!("{path}.{index}.weight"),
            FieldCode::WeightRange,
        );
        if criterion.is_price {
            let at = format!("{path}.{index}.is_price");
            let commercial = stage.kind == StageKind::Commercial;
            errors.require(commercial, at.as_str(), FieldCode::PriceStage);
            errors.require(!has_price, at, FieldCode::OnePrice);
            has_price = true;
        }
    }
    let titles = stage.criteria.iter().map(|c| c.title.as_str());
    check_titles(titles, path, errors);
}

/// Названия заполнены и не повторяются без учёта регистра.
fn check_titles<'a>(titles: impl Iterator<Item = &'a str>, path: &str, errors: &mut FieldErrors) {
    let mut seen = HashSet::new();
    for (index, title) in titles.enumerate() {
        let at = format!("{path}.{index}.title");
        errors.filled(at.as_str(), title);
        errors.require(seen.insert(title.to_lowercase()), at, FieldCode::Duplicate);
    }
}
