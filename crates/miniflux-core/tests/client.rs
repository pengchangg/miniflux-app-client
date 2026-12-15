use miniflux_core::miniflux::{EntryQuery, EntryStatus, MinifluxClient};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn entries_sends_auth_and_delta_query_and_parses_api_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/entries"))
        .and(header("X-Auth-Token", "secret-token"))
        .and(query_param("changed_after", "1700000000"))
        .and(query_param("order", "changed_at"))
        .and(query_param("direction", "asc"))
        .and(query_param("limit", "100"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total": 1,
            "entries": [{
                "id": 9,
                "feed_id": 3,
                "status": "unread",
                "title": "Hello",
                "url": "https://example.org/9",
                "content": "<p>Body</p>",
                "author": "Alice",
                "published_at": "2026-12-01T10:00:00Z",
                "changed_at": "2026-12-01T10:00:00Z",
                "starred": false,
                "reading_time": 2
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = MinifluxClient::new(server.uri(), "secret-token").unwrap();
    let response = client
        .entries(&EntryQuery {
            changed_after: Some(1_700_000_000),
            order: Some("changed_at".into()),
            direction: Some("asc".into()),
            limit: Some(100),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(response.total, 1);
    assert_eq!(response.entries.len(), 1);
    assert_eq!(response.entries[0].content, "<p>Body</p>");
    assert_eq!(
        response.entries[0].changed_at.as_deref(),
        Some("2026-12-01T10:00:00Z")
    );
    assert_eq!(response.entries[0].status, EntryStatus::Unread);
    server.verify().await;
}

#[tokio::test]
async fn update_entries_uses_idempotent_batch_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/v1/entries"))
        .and(header("X-Auth-Token", "secret-token"))
        .and(body_json(json!({
            "entry_ids": [1, 2],
            "status": "read",
            "starred": true
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = MinifluxClient::new(server.uri(), "secret-token").unwrap();
    client
        .update_entries(&[1, 2], Some(EntryStatus::Read), Some(true))
        .await
        .unwrap();
    server.verify().await;
}

#[tokio::test]
async fn me_and_version_use_expected_endpoints() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .and(header("X-Auth-Token", "secret-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 5,
            "username": "reader"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/version"))
        .and(header("X-Auth-Token", "secret-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "version": "2.3.6",
            "commit": "abc123",
            "build_date": "2026-12-04T04:41:37Z"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = MinifluxClient::new(format!("{}/", server.uri()), "secret-token").unwrap();
    let user = client.me().await.unwrap();
    assert_eq!(user.id, 5);
    let version = client.version().await.unwrap();
    assert_eq!(version.version, "2.3.6");
    server.verify().await;
}

#[tokio::test]
async fn api_errors_include_status_and_message() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(ResponseTemplate::new(401).set_body_string("bad token"))
        .mount(&server)
        .await;

    let client = MinifluxClient::new(server.uri(), "bad").unwrap();
    let error = client.me().await.unwrap_err();
    let message = error.to_string();
    assert!(message.contains("401"));
    assert!(message.contains("bad token"));
}

#[tokio::test]
async fn client_validates_configuration_and_updates() {
    assert!(MinifluxClient::new("", "token").is_err());
    assert!(MinifluxClient::new("ftp://example.org", "token").is_err());
    assert!(MinifluxClient::new("https://example.org", "  ").is_err());

    let client = MinifluxClient::new("https://example.org", "token").unwrap();
    assert!(client
        .update_entries(&[], Some(EntryStatus::Read), None)
        .await
        .is_err());
    assert!(client.update_entries(&[1], None, None).await.is_err());
}

#[tokio::test]
async fn mark_all_read_by_ids_uses_explicit_ids() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/v1/entries"))
        .and(body_json(json!({
            "entry_ids": [10, 11, 12],
            "status": "read"
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = MinifluxClient::new(server.uri(), "token").unwrap();
    client.mark_all_read_by_ids(&[10, 11, 12]).await.unwrap();
    server.verify().await;
}
