//! Поля типа тендера: описание, которое задаёт администратор, и проверка значений по нему.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use utoipa::ToSchema;

use crate::error::{ApiError, FieldCode, FieldErrors};
use crate::money::Tiyn;
use crate::tender_stages::StageKind;

/// Вид значения. В скобках то, что передаётся в JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// Одна строка.
    String,
    /// Текст с переносами строк.
    Text,
    /// Целое число.
    Integer,
    /// Сумма в тенге (целое число тиынов).
    Amount,
    /// Дата (`2026-12-31`).
    Date,
    /// Да или нет (`true`, `false`).
    Boolean,
    /// Одно значение из `options`.
    Choice,
}

/// Кто видит значение. Поставщик своё предложение видит всегда.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum VisibleTo {
    /// Все, кто видит тендер, включая гостя.
    Everyone,
    /// Аккредитованные поставщики и сотрудники.
    Participants,
    /// Только сотрудники.
    Staff,
}

/// Описание поля. Порядок полей в списке и есть порядок на экране.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldSpec {
    /// Имя, под которым хранится значение: латинские буквы, цифры и `_`, не длиннее 40.
    key: String,
    /// Подпись на экране.
    title: String,
    kind: FieldKind,
    required: bool,
    /// Этап, на котором поле заполняет поставщик. Пусто: заполняет менеджер в карточке тендера.
    stage: Option<StageKind>,
    /// Для поля поставщика допустимо только `staff`: чужое предложение другим не видно.
    visible_to: VisibleTo,
    /// Варианты для `choice`, не меньше двух. У остальных видов список пуст.
    #[serde(default)]
    options: Vec<String>,
}

const KEY_MAX_CHARS: usize = 40;

impl FieldSpec {
    pub fn trimmed(self) -> Self {
        Self {
            title: self.title.trim().to_string(),
            options: self.options.iter().map(|o| o.trim().to_string()).collect(),
            ..self
        }
    }
}

/// Проверяет описания. Поле поставщика должно ссылаться на этап из `stages`. `path` это место списка в запросе: ошибка придёт как `путь.номер.свойство`.
pub fn check_specs(
    specs: &[FieldSpec],
    stages: &[StageKind],
    path: &str,
    errors: &mut FieldErrors,
) {
    let mut keys = HashSet::new();
    for (index, spec) in specs.iter().enumerate() {
        let at = |name: &str| format!("{path}.{index}.{name}");
        errors.filled(at("title"), &spec.title);
        errors.require(is_key(&spec.key), at("key"), FieldCode::KeyFormat);
        errors.require(keys.insert(&spec.key), at("key"), FieldCode::Duplicate);
        if let Some(stage) = spec.stage {
            let price_only = stage == StageKind::Rebid;
            errors.require(!price_only, at("stage"), FieldCode::PriceOnly);
            errors.require(
                stages.contains(&stage),
                at("stage"),
                FieldCode::StageMissing,
            );
            let hidden = spec.visible_to == VisibleTo::Staff;
            errors.require(hidden, at("visible_to"), FieldCode::StaffOnly);
        }

        if spec.kind == FieldKind::Choice {
            let enough = spec.options.len() >= 2;
            errors.require(enough, at("options"), FieldCode::TwoOptions);
        } else {
            let none = spec.options.is_empty();
            errors.require(none, at("options"), FieldCode::NotAllowed);
        }
        let mut options = HashSet::new();
        for (number, option) in spec.options.iter().enumerate() {
            let at = format!("{path}.{index}.options.{number}");
            errors.filled(at.as_str(), option);
            errors.require(options.insert(option), at, FieldCode::Duplicate);
        }
    }
}

fn is_key(key: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    !key.is_empty() && key.len() <= KEY_MAX_CHARS && key.chars().all(allowed)
}

/// Проверяет значения и возвращает их без пустых и лишних пробелов. `stage` это этап предложения
/// или `None` для карточки тендера. Поле другого этапа и чужое поле считаются лишними.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "значения появятся вместе с тендерами, в шаге 4")
)]
pub fn check_values(
    specs: &[FieldSpec],
    stage: Option<StageKind>,
    values: &Map<String, Value>,
) -> Result<Map<String, Value>, ApiError> {
    let specs: Vec<&FieldSpec> = specs.iter().filter(|s| s.stage == stage).collect();
    let mut errors = FieldErrors::default();
    let mut checked = Map::new();
    for spec in &specs {
        let at = format!("values.{}", spec.key);
        match values.get(&spec.key).filter(|value| !is_empty(value)) {
            None => errors.require(!spec.required, at, FieldCode::Required),
            Some(value) => match check_value(spec, value) {
                Ok(value) => {
                    checked.insert(spec.key.clone(), value);
                }
                Err(code) => errors.require(false, at, code),
            },
        }
    }
    for key in values.keys() {
        let known = specs.iter().any(|spec| spec.key == *key);
        errors.require(known, format!("values.{key}"), FieldCode::Unknown);
    }
    errors.finish()?;
    Ok(checked)
}

fn is_empty(value: &Value) -> bool {
    value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty())
}

/// Наибольшее целое, которое браузер передаёт без потери точности: 2^53 - 1.
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

fn check_value(spec: &FieldSpec, value: &Value) -> Result<Value, FieldCode> {
    let text = value.as_str().map(str::trim);
    let integer = value
        .as_i64()
        .filter(|n| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(n));
    match spec.kind {
        FieldKind::String => match text {
            Some(text) if text.contains(['\n', '\r']) => Err(FieldCode::SingleLine),
            Some(text) => Ok(text.into()),
            None => Err(FieldCode::Wrong),
        },
        FieldKind::Text => text.map(Value::from).ok_or(FieldCode::Wrong),
        FieldKind::Integer => integer.map(Value::from).ok_or(FieldCode::IntegerFormat),
        FieldKind::Amount => integer
            .and_then(|n| Tiyn::new(n).ok())
            .map(|tiyn| tiyn.get().into())
            .ok_or(FieldCode::AmountFormat),
        FieldKind::Date => text
            .filter(|text| is_date(text))
            .map(Value::from)
            .ok_or(FieldCode::DateFormat),
        FieldKind::Boolean => value.as_bool().map(Value::from).ok_or(FieldCode::Wrong),
        FieldKind::Choice => text
            .filter(|text| spec.options.iter().any(|option| option == text))
            .map(Value::from)
            .ok_or(FieldCode::NotAllowed),
    }
}

/// Ровно `ГГГГ-ММ-ДД`, годы как в фильтрах журналов.
fn is_date(text: &str) -> bool {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .is_ok_and(|date| date.to_string() == text && (2000..=2100).contains(&date.year()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(kind: &str, required: bool, stage: Value) -> FieldSpec {
        let options = if kind == "choice" {
            json!(["Опт", "Розница"])
        } else {
            json!([])
        };
        serde_json::from_value(json!({
            "key": "f", "title": "Поле", "kind": kind, "required": required,
            "stage": stage, "visible_to": "staff", "options": options,
        }))
        .unwrap()
    }

    /// Проверенное значение, `null` вместо пустого или код ошибки поля.
    fn check(spec: &FieldSpec, values: Value) -> Result<Value, Value> {
        let values = values.as_object().unwrap();
        match check_values(std::slice::from_ref(spec), None, values) {
            Ok(checked) => Ok(checked.get("f").cloned().unwrap_or_default()),
            Err(error) => Err(
                serde_json::to_value(error.body("x")).unwrap()["fields"]["values.f"]["code"].take(),
            ),
        }
    }

    #[test]
    fn every_kind_accepts_only_its_values() {
        let cases = [
            ("string", json!(" Алматы "), Ok(json!("Алматы"))),
            ("string", json!("две\nстроки"), Err("SINGLE_LINE")),
            ("string", json!(5), Err("WRONG")),
            ("text", json!("две\nстроки"), Ok(json!("две\nстроки"))),
            ("text", json!(["а"]), Err("WRONG")),
            ("integer", json!(-7), Ok(json!(-7))),
            ("integer", json!(0), Ok(json!(0))),
            ("integer", json!(1.5), Err("INTEGER_FORMAT")),
            ("integer", json!("7"), Err("INTEGER_FORMAT")),
            (
                "integer",
                json!(9_007_199_254_740_992_i64),
                Err("INTEGER_FORMAT"),
            ),
            ("amount", json!(125_000_050), Ok(json!(125_000_050))),
            ("amount", json!(0), Ok(json!(0))),
            ("amount", json!(-1), Err("AMOUNT_FORMAT")),
            ("amount", json!(10.5), Err("AMOUNT_FORMAT")),
            ("date", json!("2028-02-29"), Ok(json!("2028-02-29"))),
            ("date", json!("2027-02-29"), Err("DATE_FORMAT")),
            ("date", json!("2027-2-9"), Err("DATE_FORMAT")),
            ("date", json!("31.12.2026"), Err("DATE_FORMAT")),
            ("date", json!("0020-01-01"), Err("DATE_FORMAT")),
            ("boolean", json!(false), Ok(json!(false))),
            ("boolean", json!("да"), Err("WRONG")),
            ("choice", json!("Опт"), Ok(json!("Опт"))),
            ("choice", json!("опт"), Err("NOT_ALLOWED")),
        ];
        for (kind, value, expected) in cases {
            let name = format!("{kind} {value}");
            let got = check(&spec(kind, true, Value::Null), json!({"f": value}));
            assert_eq!(got, expected.map_err(|code| json!(code)), "{name}");
        }
    }

    #[test]
    fn empty_value_fails_only_when_required() {
        for kind in [
            "string", "text", "integer", "amount", "date", "boolean", "choice",
        ] {
            for values in [json!({}), json!({"f": null}), json!({"f": "  "})] {
                let got = check(&spec(kind, true, Value::Null), values.clone());
                assert_eq!(got, Err(json!("REQUIRED")), "{kind} {values}");
                let got = check(&spec(kind, false, Value::Null), values.clone());
                assert_eq!(got, Ok(Value::Null), "{kind} {values}");
            }
        }
    }

    #[test]
    fn extra_and_foreign_fields_are_rejected() {
        for kind in [
            "string", "text", "integer", "amount", "date", "boolean", "choice",
        ] {
            let values = json!({"f": null, "other": 1});
            let error = check_values(
                &[spec(kind, false, Value::Null)],
                None,
                values.as_object().unwrap(),
            )
            .unwrap_err();
            let body = serde_json::to_value(error.body("x")).unwrap();
            assert_eq!(
                body["fields"],
                json!({"values.other": {"code": "UNKNOWN"}}),
                "{kind}"
            );
        }
        // Поле поставщика: менеджеру его не заполнить, а обязательность его не касается.
        let foreign = spec("integer", true, json!("technical"));
        assert_eq!(check(&foreign, json!({"f": 1})), Err(json!("UNKNOWN")));
        assert_eq!(check(&foreign, json!({})), Ok(Value::Null));
        // Поставщик заполняет его только на своём этапе.
        let values = json!({"f": 1});
        for (stage, accepted) in [(StageKind::Technical, true), (StageKind::Commercial, false)] {
            let result = check_values(
                std::slice::from_ref(&foreign),
                Some(stage),
                values.as_object().unwrap(),
            );
            assert_eq!(result.is_ok(), accepted, "{stage:?}");
        }
    }
}
