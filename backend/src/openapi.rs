use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
};

#[derive(OpenApi)]
#[openapi(
    info(title = "Zimmer Tender API", description = "Тендерная площадка"),
    paths(
        crate::http::health,
        crate::auth::register,
        crate::auth::login,
        crate::auth::logout,
        crate::auth::refresh,
        crate::auth::me,
        crate::auth::password,
        crate::suppliers::profile,
        crate::suppliers::update_profile,
        crate::suppliers::list_suppliers,
        crate::suppliers::supplier_detail,
        crate::suppliers::decide,
        crate::admin::list_users,
        crate::admin::create_user,
        crate::admin::update_user,
        crate::admin::reset_password,
        crate::audit::list,
        crate::error_log::list,
        crate::system::status,
        crate::categories::list,
        crate::categories::create,
        crate::categories::update,
        crate::settings::get,
        crate::settings::update,
        crate::tender_types::list,
        crate::tender_types::create,
        crate::tender_types::update,
    ),
    security(("bearer" = [])),
    modifiers(&SecuritySchemes)
)]
pub struct ApiDoc;

struct SecuritySchemes;

impl Modify for SecuritySchemes {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        // Cargo.toml без лицензии даёт в схеме пустое имя.
        openapi.info.license = None;
        let components = openapi.components.get_or_insert_default();
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
        components.add_security_scheme(
            "refresh_cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new("refresh_token"))),
        );
    }
}

/// Схема в том виде, в каком она лежит в `docs/openapi.json`.
pub fn schema_json() -> Result<String, serde_json::Error> {
    ApiDoc::openapi().to_pretty_json().map(|json| json + "\n")
}
