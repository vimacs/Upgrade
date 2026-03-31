use reqwest::StatusCode;

mod common;

#[tokio::test]
#[serial_test::serial]
async fn register_and_login_flow() {
    let ctx = common::TestContext::new().await;

    // Register
    let resp = ctx
        .client
        .post(ctx.url("/api/auth/register"))
        .json(&serde_json::json!({
            "email": "test@example.com",
            "password": "password123",
            "name": "Test User"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert!(body["token"].is_string());
    assert_eq!(body["user"]["email"], "test@example.com");
    assert_eq!(body["user"]["email_verified"], false);

    // Login with same credentials
    let resp = ctx
        .client
        .post(ctx.url("/api/auth/login"))
        .json(&serde_json::json!({
            "email": "test@example.com",
            "password": "password123"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = resp.json().await.unwrap();
    let token = body["token"].as_str().unwrap();

    // Access /me with token
    let resp = ctx
        .client
        .get(ctx.url("/api/auth/me"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["name"], "Test User");
}

#[tokio::test]
#[serial_test::serial]
async fn login_wrong_password_returns_401() {
    let ctx = common::TestContext::new().await;

    // Register
    ctx.client
        .post(ctx.url("/api/auth/register"))
        .json(&serde_json::json!({
            "email": "wrong@example.com",
            "password": "password123",
            "name": "Test"
        }))
        .send()
        .await
        .unwrap();

    // Login with wrong password
    let resp = ctx
        .client
        .post(ctx.url("/api/auth/login"))
        .json(&serde_json::json!({
            "email": "wrong@example.com",
            "password": "wrongpassword"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
#[serial_test::serial]
async fn register_short_password_returns_400() {
    let ctx = common::TestContext::new().await;

    let resp = ctx
        .client
        .post(ctx.url("/api/auth/register"))
        .json(&serde_json::json!({
            "email": "short@example.com",
            "password": "short",
            "name": "Test"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
#[serial_test::serial]
async fn me_without_token_returns_401() {
    let ctx = common::TestContext::new().await;

    let resp = ctx
        .client
        .get(ctx.url("/api/auth/me"))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
