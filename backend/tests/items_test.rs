use reqwest::StatusCode;

mod common;

async fn register_and_get_token(ctx: &common::TestContext, email: &str) -> String {
    let resp = ctx
        .client
        .post(ctx.url("/api/auth/register"))
        .json(&serde_json::json!({
            "email": email,
            "password": "password123",
            "name": "Test User"
        }))
        .send()
        .await
        .unwrap();

    let body: serde_json::Value = resp.json().await.unwrap();
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
#[serial_test::serial]
async fn crud_items_lifecycle() {
    let ctx = common::TestContext::new().await;
    let token = register_and_get_token(&ctx, "items@example.com").await;

    // Create item
    let resp = ctx
        .client
        .post(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({
            "title": "Test Item",
            "description": "A test item"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let item: serde_json::Value = resp.json().await.unwrap();
    let item_id = item["id"].as_str().unwrap();
    assert_eq!(item["title"], "Test Item");
    assert_eq!(item["completed"], false);

    // List items
    let resp = ctx
        .client
        .get(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["total"], 1);
    assert_eq!(body["data"][0]["title"], "Test Item");

    // Update item
    let resp = ctx
        .client
        .put(ctx.url(&format!("/api/items/{item_id}")))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({ "completed": true }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let item: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(item["completed"], true);

    // Delete item
    let resp = ctx
        .client
        .delete(ctx.url(&format!("/api/items/{item_id}")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);

    // Verify deleted
    let resp = ctx
        .client
        .get(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["total"], 0);
}

#[tokio::test]
#[serial_test::serial]
async fn items_are_scoped_to_user() {
    let ctx = common::TestContext::new().await;
    let token1 = register_and_get_token(&ctx, "user1@example.com").await;
    let token2 = register_and_get_token(&ctx, "user2@example.com").await;

    // User 1 creates item
    ctx.client
        .post(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token1}"))
        .json(&serde_json::json!({ "title": "User 1 Item" }))
        .send()
        .await
        .unwrap();

    // User 2 should see no items
    let resp = ctx
        .client
        .get(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token2}"))
        .send()
        .await
        .unwrap();

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["total"], 0);
}

#[tokio::test]
#[serial_test::serial]
async fn search_items_by_query() {
    let ctx = common::TestContext::new().await;
    let token = register_and_get_token(&ctx, "search@example.com").await;

    // Create items
    for title in ["Buy groceries", "Fix the bug", "Read a book"] {
        ctx.client
            .post(ctx.url("/api/items"))
            .header("Authorization", format!("Bearer {token}"))
            .json(&serde_json::json!({ "title": title }))
            .send()
            .await
            .unwrap();
    }

    // Search for "bug"
    let resp = ctx
        .client
        .get(ctx.url("/api/items?q=bug"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["total"], 1);
    assert_eq!(body["data"][0]["title"], "Fix the bug");
}

#[tokio::test]
#[serial_test::serial]
async fn filter_items_by_completed() {
    let ctx = common::TestContext::new().await;
    let token = register_and_get_token(&ctx, "filter@example.com").await;

    // Create and complete one item
    let resp = ctx
        .client
        .post(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({ "title": "Done" }))
        .send()
        .await
        .unwrap();
    let item: serde_json::Value = resp.json().await.unwrap();
    let item_id = item["id"].as_str().unwrap();

    ctx.client
        .put(ctx.url(&format!("/api/items/{item_id}")))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({ "completed": true }))
        .send()
        .await
        .unwrap();

    // Create uncompleted item
    ctx.client
        .post(ctx.url("/api/items"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({ "title": "Not Done" }))
        .send()
        .await
        .unwrap();

    // Filter completed only
    let resp = ctx
        .client
        .get(ctx.url("/api/items?completed=true"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();

    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["total"], 1);
    assert_eq!(body["data"][0]["title"], "Done");
}
