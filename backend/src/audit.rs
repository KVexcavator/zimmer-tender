use sqlx::postgres::PgQueryResult;

pub async fn record(
    conn: &mut sqlx::PgConnection,
    actor_id: Option<i64>,
    action: &str,
    object_type: &str,
    object_id: Option<&str>,
    ip: Option<&str>,
    details: serde_json::Value,
) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log (actor_id, action, object_type, object_id, ip, details) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor_id)
    .bind(action)
    .bind(object_type)
    .bind(object_id)
    .bind(ip)
    .bind(details)
    .execute(&mut *conn)
    .await
}
