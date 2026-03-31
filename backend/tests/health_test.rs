use reqwest::StatusCode;

mod common;

#[tokio::test]
#[serial_test::serial]
async fn health_check_returns_status() {
    let ctx = common::TestContext::new().await;

    let resp = ctx.client.get(ctx.url("/api/health")).send().await.unwrap();

    assert_eq!(resp.status(), StatusCode::OK);

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["status"], "healthy");
    assert_eq!(body["postgres"], true);
    assert_eq!(body["redis"], true);
}
