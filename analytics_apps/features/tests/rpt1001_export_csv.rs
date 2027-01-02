#![cfg(feature = "postgres-integration")]
mod support;

use axum::http::StatusCode;
use axum::http::header;
use support::http::body_text;
use support::http::get;
use support::http::post_form;
use support::http::response_cookie;

#[sqlx::test(migrations = "./migrations")]
async fn authenticated_admin_exports_only_selected_source_csv(pool: sqlx::PgPool) {
    support::admin(&pool, "first-password-39").await;
    for (source, kind) in [
        ("web_chat", "chat.message.persisted"),
        ("web_chat", "chat.room.created"),
        ("desktop_pet", "pet.sleep.started"),
    ] {
        sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type) VALUES($1,$2,1,$3)")
            .bind(source).bind(uuid::Uuid::new_v4().to_string()).bind(kind)
            .execute(&pool).await.unwrap();
    }
    let app = support::app(pool.clone(), "fixture-chat", "fixture-pet");
    let url = "/rpt/rpt1001/rat/export-summary/web_chat";
    let anonymous = get(app.clone(), url, None).await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    let machine = get(app.clone(), url, Some("analytics_session=fixture-chat")).await;
    assert_eq!(machine.status(), StatusCode::UNAUTHORIZED);

    let login = post_form(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        "username=admin&password=first-password-39".into(),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let first = response_cookie(&login);
    assert_eq!(
        get(app.clone(), url, Some(&first)).await.status(),
        StatusCode::FORBIDDEN
    );
    let change = get(app.clone(), "/sso/sso1002/index", Some(&first)).await;
    let csrf = body_text(change)
        .await
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_owned();
    let changed = post_form(app.clone(), "/sso/sso1002/rat/update-password",
        format!("current_password=first-password-39&new_password=next-password-39&confirm_password=next-password-39&email=day39%40example.test&csrf={csrf}"),
        Some(&first)).await;
    assert_eq!(changed.status(), StatusCode::SEE_OTHER);
    let login = post_form(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        "username=admin&password=next-password-39".into(),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let cookie = response_cookie(&login);
    let page = get(
        app.clone(),
        "/rpt/rpt1001/index?source=web_chat",
        Some(&cookie),
    )
    .await;
    assert_eq!(page.status(), StatusCode::OK);
    assert!(
        body_text(page)
            .await
            .contains("/rpt/rpt1001/rat/export-summary/web_chat")
    );

    // 兩種匯出沿用報表查詢的 NUL 拒絕規則，不能變成資料服務錯誤。
    for endpoint in ["export.csv", "daily.csv"] {
        let invalid = get(
            app.clone(),
            &format!("/rpt/rpt1001/index?source=web_chat/{endpoint}?event_type=chat%00message"),
            Some(&cookie),
        )
        .await;
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST, "{endpoint}");
    }

    let csv = get(app.clone(), url, Some(&cookie)).await;
    assert_eq!(csv.status(), StatusCode::OK);
    assert_eq!(
        csv.headers()[header::CONTENT_TYPE],
        "text/csv; charset=utf-8"
    );
    assert_eq!(
        csv.headers()[header::CONTENT_DISPOSITION],
        "attachment; filename=\"analytics-web_chat-summary.csv\""
    );
    let body = body_text(csv).await;
    assert!(body.contains("chat.message.persisted"));
    assert!(body.contains("chat.room.created"));
    assert!(!body.contains("pet.sleep.started"));
    let pet = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-summary/desktop_pet",
        Some(&cookie),
    )
    .await;
    assert_eq!(pet.status(), StatusCode::OK);
    let body = body_text(pet).await;
    assert!(body.contains("pet.sleep.started"));
    assert!(!body.contains("chat.message.persisted"));
    assert_eq!(
        get(
            app.clone(),
            "/rpt/rpt1001/rat/export-summary/unknown",
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );

    let filtered = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-summary/web_chat?event_type=chat.message.persisted",
        Some(&cookie),
    )
    .await;
    assert_eq!(filtered.status(), StatusCode::OK);
    let body = body_text(filtered).await;
    assert!(body.contains("chat.message.persisted"));
    assert!(!body.contains("chat.room.created"));
    assert!(!body.contains("pet.sleep.started"));
    let no_kind = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-summary/web_chat?event_type=missing.kind",
        Some(&cookie),
    )
    .await;
    assert_eq!(no_kind.status(), StatusCode::OK);
    assert!(!body_text(no_kind).await.contains("chat.message.persisted"));
    let normalized = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-summary/web_chat?event_type=%20invalid",
        Some(&cookie),
    )
    .await;
    assert_eq!(normalized.status(), StatusCode::OK);
    assert!(
        !body_text(normalized)
            .await
            .contains("chat.message.persisted")
    );
    let invalid = get(
        app.clone(),
        &format!(
            "/rpt/rpt1001/rat/export-summary/web_chat?event_type={}",
            "x".repeat(129)
        ),
        Some(&cookie),
    )
    .await;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let page = get(
        app.clone(),
        "/rpt/rpt1001/index?source=web_chat&event_type=chat.message.persisted",
        Some(&cookie),
    )
    .await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    assert!(
        html.contains("/rpt/rpt1001/rat/export-summary/web_chat?event_type=chat.message.persisted")
    );
    for (event, offset_days) in [("chat.message.persisted", 1_i32), ("chat.room.created", 30)] {
        sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at) VALUES('web_chat',$1,1,$2,CURRENT_TIMESTAMP - $3 * INTERVAL '1 day')")
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(event)
            .bind(offset_days)
            .execute(&pool)
            .await
            .unwrap();
    }
    let summary = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-summary/web_chat?range=week",
        Some(&cookie),
    )
    .await;
    assert_eq!(summary.status(), StatusCode::OK);
    let summary = body_text(summary).await;
    assert!(summary.contains("chat.message.persisted"));
    assert!(
        !summary.contains("chat.room.created"),
        "逾七天資料不能出現在最近七天 CSV"
    );
    let daily = get(
        app.clone(),
        "/rpt/rpt1001/rat/export-daily-report/web_chat?range=week",
        Some(&cookie),
    )
    .await;
    assert_eq!(daily.status(), StatusCode::OK);
    let daily = body_text(daily).await;
    let previous_day: String =
        sqlx::query_scalar("SELECT ((CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date-1)::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    let expired_day: String =
        sqlx::query_scalar("SELECT ((CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date-30)::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(daily.contains(&previous_day));
    assert!(!daily.contains(&expired_day), "每日 CSV 只列最近七日");
    let week = get(
        app.clone(),
        "/rpt/rpt1001/index?source=web_chat&range=week",
        Some(&cookie),
    )
    .await;
    assert_eq!(week.status(), StatusCode::OK);
    let week = body_text(week).await;
    assert!(week.contains("/rpt/rpt1001/rat/export-summary/web_chat?range=week"));
    assert!(week.contains("/rpt/rpt1001/rat/export-daily-report/web_chat?range=week"));
    let current_day: String =
        sqlx::query_scalar("SELECT ((CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date)::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    let report = get(
        app.clone(),
        "/rpt/rpt1001/index?source=web_chat&event_type=message&range=week",
        Some(&cookie),
    )
    .await;
    assert_eq!(report.status(), StatusCode::OK);
    let report = body_text(report).await.replace("&amp;", "&");
    let day_export = format!(
        "/rpt/rpt1001/rat/export-daily-report/web_chat?event_type=message&start={previous_day}&end={current_day}"
    );
    assert!(
        report.contains(&format!("href=\"{day_export}\""))
            && report.contains(&format!("aria-label=\"匯出 {previous_day} CSV\"")),
        "明細列應提供保留模糊文字與單日 UTC 邊界的下載連結"
    );
    assert_eq!(
        get(app.clone(), &day_export, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let selected = get(app.clone(), &day_export, Some(&cookie)).await;
    assert_eq!(selected.status(), StatusCode::OK);
    let selected = body_text(selected).await;
    assert_eq!(selected.lines().count(), 2);
    assert!(selected.contains(&format!(",\"{previous_day}\",1,\r\n")));
    assert!(!selected.contains(&expired_day));
    assert_utc_date_matrix(&app, &pool, &cookie).await;
    let csrf = html
        .split("action=\"/sso/sso1001/rat/delete-session\"")
        .nth(1)
        .unwrap()
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();

    let logout = post_form(
        app.clone(),
        "/sso/sso1001/rat/delete-session",
        format!("csrf={csrf}"),
        Some(&cookie),
    )
    .await;
    assert_eq!(logout.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        get(app, url, Some(&cookie)).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

/// 以正式授權報表及每日 CSV 交叉核對 UTC 邊界與未知日期。
async fn assert_utc_date_matrix(app: &axum::Router, pool: &sqlx::PgPool, cookie: &str) {
    const KIND: &str = "p0.date.matrix";
    let csv_url = format!("/rpt/rpt1001/rat/export-daily-report/web_chat?event_type={KIND}");
    let blank = get(app.clone(), &csv_url, Some(cookie)).await;
    assert_eq!(blank.status(), StatusCode::OK);
    assert_eq!(body_text(blank).await.lines().count(), 1, "零事件只有表頭");

    let save = |source: &str, time: Option<&str>| {
        sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type,occurred_at) VALUES($1,$2,1,$3,$4::timestamptz)")
            .bind(source.to_owned()).bind(uuid::Uuid::new_v4().to_string()).bind(KIND).bind(time.map(str::to_owned))
            .execute(pool)
    };
    save("web_chat", None).await.unwrap();
    save("desktop_pet", None).await.unwrap();
    let unknown = get(app.clone(), &csv_url, Some(cookie)).await;
    assert_eq!(unknown.status(), StatusCode::OK);
    assert_eq!(
        body_text(unknown).await.lines().skip(1).collect::<Vec<_>>(),
        [format!("\"web_chat\",\"{KIND}\",\"UTC\",,,,,1")]
    );

    for time in [
        "2026-11-10T23:59:59Z",
        "2026-11-11T00:00:00Z",
        "2026-11-12T00:00:00Z",
    ] {
        save("web_chat", Some(time)).await.unwrap();
    }
    save("desktop_pet", Some("2026-11-11T00:00:00Z"))
        .await
        .unwrap();
    let cases = [
        (
            "",
            "",
            "2026-11-10",
            "2026-11-13",
            vec!["2026-11-10", "2026-11-11", "2026-11-12"],
            "1",
        ),
        (
            "2026-11-11",
            "",
            "2026-11-11",
            "2026-11-13",
            vec!["2026-11-11", "2026-11-12"],
            "",
        ),
        (
            "",
            "2026-11-11",
            "2026-11-10",
            "2026-11-11",
            vec!["2026-11-10"],
            "",
        ),
        (
            "2026-11-11",
            "2026-11-12",
            "2026-11-11",
            "2026-11-12",
            vec!["2026-11-11"],
            "",
        ),
    ];
    for (start, end, inclusive, exclusive, days, unknown) in cases {
        let bounds = format!("&start={start}&end={end}");
        let dashboard = format!("/rpt/rpt1001/index?source=web_chat&event_type={KIND}{bounds}");
        let page = get(app.clone(), &dashboard, Some(cookie)).await;
        assert_eq!(page.status(), StatusCode::OK);
        let html = body_text(page).await.replace("&amp;", "&");
        let export = format!("{csv_url}{bounds}");
        assert!(
            html.contains(&format!("href=\"{export}\"")),
            "報表須提供同條件的每日匯出入口：{bounds}"
        );
        let response = get(app.clone(), &export, Some(cookie)).await;
        assert_eq!(response.status(), StatusCode::OK);
        let csv = body_text(response).await;
        let rows: Vec<_> = csv.lines().skip(1).collect();
        let expected: Vec<_> = days
            .iter()
            .map(|day| {
                format!(
                    "\"web_chat\",\"{KIND}\",\"UTC\",\"{}\",\"{}\",\"{day}\",1,{unknown}",
                    inclusive, exclusive
                )
            })
            .collect();
        assert_eq!(rows, expected, "UTC 每日資料與未知日期欄：{bounds}");
    }
}
