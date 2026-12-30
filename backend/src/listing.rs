//! Общее для журналов: период и листание по номеру записи.

use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use sqlx::{Postgres, QueryBuilder};
use utoipa::ToSchema;

use crate::error::{ApiError, ErrorCode};

const PAGE_SIZE: usize = 50;

#[derive(Serialize, ToSchema)]
pub struct Page<T> {
    items: Vec<T>,
    /// Значение `before` для следующей страницы. Пусто, если записей больше нет.
    next: Option<i64>,
}

impl<T> Page<T> {
    /// Принимает строки запроса, который закончился вызовом [`push_page`].
    pub fn new(mut items: Vec<T>, id: impl Fn(&T) -> i64) -> Self {
        let has_more = items.len() > PAGE_SIZE;
        items.truncate(PAGE_SIZE);
        let next = items.last().filter(|_| has_more).map(id);
        Self { items, next }
    }
}

/// Отбирает дни с `from` по `to` включительно, время Казахстана (UTC+5).
pub fn push_period(
    query: &mut QueryBuilder<Postgres>,
    column: &'static str,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> Result<(), ApiError> {
    // Даты вне этих лет PostgreSQL может не вместить.
    let mut days = from.iter().chain(to.iter());
    if days.any(|day| !(2000..=2100).contains(&day.year())) {
        return Err(ErrorCode::BadRequest.into());
    }
    if let Some(from) = from {
        query
            .push(" AND ")
            .push(column)
            .push(" >= ")
            .push_bind(from)
            .push("::date::timestamp AT TIME ZONE interval '5 hours'");
    }
    if let Some(to) = to {
        query
            .push(" AND ")
            .push(column)
            .push(" < (")
            .push_bind(to)
            .push("::date + 1)::timestamp AT TIME ZONE interval '5 hours'");
    }
    Ok(())
}

/// Новые записи сверху, начиная с тех, что старше `before`.
pub fn push_page(query: &mut QueryBuilder<Postgres>, id: &'static str, before: Option<i64>) {
    if let Some(before) = before {
        query.push(" AND ").push(id).push(" < ").push_bind(before);
    }
    // Лишняя строка показывает, есть ли следующая страница.
    query
        .push(" ORDER BY ")
        .push(id)
        .push(" DESC LIMIT ")
        .push_bind(PAGE_SIZE as i64 + 1);
}
