use serde_json::{Value, json};
use sqlx::PgPool;

pub async fn run(pool: &PgPool) -> Result<(), String> {
    let password = crate::auth::hash_password("Test1234!")?;

    let users = [
        ("admin@example.kz", "Айгуль Садыкова", "admin"),
        ("manager@example.kz", "Данияр Ахметов", "manager"),
        ("expert@example.kz", "Елена Ким", "expert"),
        ("approver@example.kz", "Марат Оспанов", "approver"),
    ];

    for (email, name, role) in users {
        sqlx::query(
            "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
             VALUES ($1,$2,$3,$4,true,false) \
             ON CONFLICT ((lower(email))) DO NOTHING",
        )
        .bind(email)
        .bind(&password)
        .bind(name)
        .bind(role)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    }

    // email, имя пользователя, компания, БИН, статус
    let suppliers = [
        (
            "accredited@example.kz",
            "АО Альфа Снаб",
            Some("АО Альфа Снаб"),
            Some("770100000001"),
            "accredited",
        ),
        (
            "pending@example.kz",
            "ТОО Бета Сервис",
            Some("ТОО Бета Сервис"),
            Some("770100000002"),
            "pending",
        ),
        (
            "rejected@example.kz",
            "ИП Гамма",
            Some("ИП Гамма"),
            Some("770100000003"),
            "rejected",
        ),
        (
            "incomplete@example.kz",
            "Новый поставщик",
            None,
            None,
            "incomplete",
        ),
    ];

    for (email, full_name, name, bin, status) in suppliers {
        let user_id = sqlx::query(
            "INSERT INTO users (email,password_hash,full_name,role,is_active,must_change_password) \
             VALUES ($1,$2,$3,'supplier',true,false) \
             ON CONFLICT ((lower(email))) DO UPDATE SET email=EXCLUDED.email \
             RETURNING id",
        )
        .bind(email)
        .bind(&password)
        .bind(full_name)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;

        let id: i64 = sqlx::Row::try_get(&user_id, "id").map_err(|e| e.to_string())?;
        sqlx::query(
            "INSERT INTO suppliers (user_id,name,bin,status) VALUES ($1,$2,$3,$4) \
             ON CONFLICT (user_id) DO UPDATE SET name=EXCLUDED.name, bin=EXCLUDED.bin, status=EXCLUDED.status",
        )
        .bind(id)
        .bind(name)
        .bind(bin)
        .bind(status)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    }

    tender_types(pool).await?;
    categories(pool).await?;
    tracing::info!("seed completed");
    Ok(())
}

/// Добавляются только в пустой список: иначе переименованный тип появился бы второй раз.
async fn tender_types(pool: &PgPool) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let filled: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM tender_types)")
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    if filled {
        return Ok(());
    }
    for (title, settings) in [("Товары", goods()), ("Услуги", services())] {
        let settings = serde_json::from_value(settings).map_err(|e| format!("{title}: {e}"))?;
        crate::tender_types::add_ready(&mut tx, title, settings)
            .await
            .map_err(|e| format!("{title}: {e:?}"))?;
    }
    tx.commit().await.map_err(|e| e.to_string())
}

/// Тоже только в пустой список.
async fn categories(pool: &PgPool) -> Result<(), String> {
    let titles = [
        "Канцелярские товары",
        "Мебель",
        "Компьютерная техника",
        "Перевозки и логистика",
        "Ремонт и обслуживание",
        "Уборка",
    ];
    sqlx::query(
        "INSERT INTO categories (title) SELECT unnest($1::text[]) \
         WHERE NOT EXISTS (SELECT 1 FROM categories)",
    )
    .bind(titles.as_slice())
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn goods() -> Value {
    json!({
        "description": "Поставка товаров с понятными характеристиками. Главное: цена, затем срок поставки",
        "fields": [
            {"key": "field_1", "title": "Место поставки", "kind": "string", "required": true,
             "stage": null, "visible_to": "everyone", "options": []},
            {"key": "field_2", "title": "Гарантия не меньше, месяцев", "kind": "integer", "required": false,
             "stage": null, "visible_to": "everyone", "options": []},
            {"key": "field_3", "title": "Срок поставки, дней", "kind": "integer", "required": true,
             "stage": "commercial", "visible_to": "staff", "options": []},
        ],
        "stages": [
            {"kind": "qualification", "days": 7, "criteria": [], "documents": [
                {"title": "Справка о регистрации компании", "required": true},
                {"title": "Сертификаты на товар", "required": true},
            ]},
            {"kind": "commercial", "days": 7, "documents": [], "criteria": [
                {"title": "Цена", "weight": 80, "is_price": true},
                {"title": "Срок поставки", "weight": 20, "is_price": false},
            ]},
            {"kind": "rebid", "days": 3, "criteria": [], "documents": []},
        ],
    })
}

fn services() -> Value {
    json!({
        "description": "Работы и услуги, где важны опыт и качество, а не только цена",
        "fields": [
            {"key": "field_1", "title": "Место оказания услуг", "kind": "string", "required": true,
             "stage": null, "visible_to": "everyone", "options": []},
            {"key": "field_2", "title": "Опыт компании, лет", "kind": "integer", "required": true,
             "stage": "technical", "visible_to": "staff", "options": []},
        ],
        "stages": [
            {"kind": "qualification", "days": 7, "criteria": [], "documents": [
                {"title": "Справка о регистрации компании", "required": true},
            ]},
            {"kind": "technical", "days": 7, "documents": [
                {"title": "Портфолио", "required": true},
            ], "criteria": [
                {"title": "Опыт", "weight": 20, "is_price": false},
                {"title": "Качество", "weight": 30, "is_price": false},
            ]},
            {"kind": "commercial", "days": 7, "documents": [], "criteria": [
                {"title": "Цена", "weight": 50, "is_price": true},
            ]},
        ],
    })
}
