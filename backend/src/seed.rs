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

    tracing::info!("seed completed");
    Ok(())
}
