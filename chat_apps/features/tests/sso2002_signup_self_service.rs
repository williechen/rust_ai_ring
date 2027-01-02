use axum::body::Body;
use axum::http::Request;
use axum::http::StatusCode;
use tower::ServiceExt;
#[tokio::test]
async fn actual_signup_default_role_reaches_self_service_without_fixture_grants() {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    chat_features::common::database::migrate(&pool)
        .await
        .unwrap();
    let app = axum::Router::new()
        .nest(
            "/mbr/mbr2001",
            chat_features::mbr::mbr2001::api_router::signup::routes(
                pool.clone(),
                chat_features::config::composition::member_identity(pool.clone()),
            ),
        )
        .nest(
            "/sso/sso2001",
            chat_features::sso::sso2001::api_router::signin::routes(pool.clone()),
        )
        .nest(
            "/sso/sso2002",
            chat_features::sso::sso2002::api_router::password::routes(
                pool.clone(),
                chat_features::config::composition::member_identity(pool.clone()),
                chat_features::config::composition::member_checks(),
            ),
        )
        .nest(
            "/mbr/mbr2002",
            chat_features::mbr::mbr2002::api_router::profile::routes(
                pool.clone(),
                chat_features::config::composition::member_profile_store(pool.clone()),
                chat_features::config::composition::member_identity(pool.clone()),
            ),
        );
    let signup=app.clone().oneshot(Request::post("/mbr/mbr2001/rat/create-member").header("origin","http://127.0.0.1:3000").header("content-type","application/x-www-form-urlencoded").body(Body::from("username=real_signup&email=real%40example.test&display_name=Real&password=signup-password")).unwrap()).await.unwrap();
    assert_eq!(signup.status(), StatusCode::SEE_OTHER);
    let exceptions: i64 = sqlx::query_scalar("SELECT count(*) FROM mbr_user_perm")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        exceptions, 0,
        "no personal fixture grants may mask role wiring"
    );
    let login = app
        .clone()
        .oneshot(
            Request::post("/sso/sso2001/rat/create-session")
                .header("origin", "http://127.0.0.1:3000")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("username=real_signup&password=signup-password"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let cookie = login.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    for path in ["/mbr/mbr2002/profile", "/sso/sso2002/index"] {
        let response = app
            .clone()
            .oneshot(
                Request::get(path)
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "actual registered user's default-role self action: {path}"
        );
    }
}
