//! Lunar public HTTP API client tests over the scripted mock transport. No network.
//!
//! Fixtures use the examples carried in `api.lunarclientprod.com/openapi.json`:
//! UUID `3a870b6c-7b93-40e7-acb4-26f566360637`, username `ThatKawaiiSam`, rank
//! `DEVELOPER`/`Developer`/`#55FFFF`, Lunar+ `#FFAA00`, badge `Trophy`.

use ojbs_accounts::lunar_api::{
    is_iso8601_duration, normalize_uuid, ApiError, AppearanceResponse, EquippedBadge,
    EquippedCosmetic, GrantCosmeticsRequest, GrantCosmeticsResponse, HttpMethod, HttpResponse,
    HttpTransport, LunarApi, MockHttpTransport, Rank, RateLimitedBody, RevokeCosmeticsRequest,
    RevokeCosmeticsResponse, TransportError, UserAppearance, API_BASE, APPEARANCE_CACHE_TTL_MS,
    DEFAULT_RATE_LIMIT_BACKOFF_MS, MAX_API_RESPONSE_BYTES, MAX_COSMETIC_IDS,
    MAX_RATE_LIMIT_BACKOFF_MS,
};

const UUID: &str = "3a870b6c-7b93-40e7-acb4-26f566360637";
const UUID_COMPACT_UPPER: &str = "3A870B6C7B9340E7ACB426F566360637";
const BADGE_URL: &str =
    "https://textures.lunarclientcdn.com/file/3b7f3ef5493a9b0d5a8edafce94ee52160602488";

const APPEARANCE_200: &str = r##"{
  "user": {
    "uuid": "3a870b6c-7b93-40e7-acb4-26f566360637",
    "username": "ThatKawaiiSam",
    "rank": { "id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF" },
    "logoColorHex": "#55FFFF",
    "lunarPlusColorHex": "#FFAA00",
    "equippedBadge": {
      "id": 1,
      "name": "Trophy",
      "imageUrl": "https://textures.lunarclientcdn.com/file/3b7f3ef5493a9b0d5a8edafce94ee52160602488"
    },
    "cosmetics": [
      {
        "id": 42,
        "name": "Cloak",
        "category": "cloak",
        "imageUrl": "https://textures.lunarclientcdn.com/file/3b7f3ef5493a9b0d5a8edafce94ee52160602488"
      }
    ]
  }
}"##;

fn sample_appearance() -> UserAppearance {
    UserAppearance {
        uuid: UUID.to_string(),
        username: "ThatKawaiiSam".to_string(),
        rank: Rank {
            id: "DEVELOPER".to_string(),
            name: "Developer".to_string(),
            color_hex: "#55FFFF".to_string(),
        },
        logo_color_hex: "#55FFFF".to_string(),
        lunar_plus_color_hex: Some("#FFAA00".to_string()),
        equipped_badge: Some(EquippedBadge {
            id: 1,
            name: "Trophy".to_string(),
            image_url: BADGE_URL.to_string(),
        }),
        cosmetics: vec![EquippedCosmetic {
            id: 42,
            name: "Cloak".to_string(),
            category: "cloak".to_string(),
            image_url: BADGE_URL.to_string(),
        }],
    }
}

fn api(mock: MockHttpTransport) -> LunarApi<MockHttpTransport> {
    LunarApi::new(mock)
}

// ---------------------------------------------------------------------------
// Appearance: success, request shape, serde, UUID normalization
// ---------------------------------------------------------------------------

#[test]
fn appearance_success_parses_fixture_and_sends_expected_request() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, APPEARANCE_200);
    let client = api(mock.clone());

    let user = client.appearance(UUID, 1_000).unwrap().unwrap();
    assert_eq!(user, sample_appearance());
    assert_eq!(
        client.cached_appearance(UUID, 1_000 + APPEARANCE_CACHE_TTL_MS - 1),
        Some(Some(sample_appearance()))
    );

    let requests = mock.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(
        request.url,
        format!("{API_BASE}/v1/user/{UUID}/appearance")
    );
    assert_eq!(request.body, None);
    assert!(request
        .headers
        .iter()
        .any(|(name, value)| name == "Accept" && value == "application/json"));
    assert!(request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("user-agent")));
    // Public endpoint: no Authorization header.
    assert!(!request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("authorization")));
}

#[test]
fn appearance_uuid_is_normalized_to_canonical_dashed_lowercase() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, APPEARANCE_200);
    let client = api(mock.clone());

    let user = client.appearance(UUID_COMPACT_UPPER, 10).unwrap().unwrap();
    assert_eq!(user.uuid, UUID);
    assert_eq!(
        mock.requests()[0].url,
        format!("{API_BASE}/v1/user/{UUID}/appearance")
    );
    // The dashed lowercase lookup hits the same cache entry.
    mock.push_json(200, APPEARANCE_200);
    assert!(client.appearance(UUID, 20).unwrap().is_some());
    assert_eq!(mock.request_count(), 1);

    // Garbage UUIDs fail before any transport call.
    for bad in ["", "not-a-uuid", "3a870b6c7b9340e7acb426f56636063", "3a870b6c-7b93-40e7-acb4-26f56636063g"] {
        assert_eq!(client.appearance(bad, 30), Err(ApiError::InvalidUuid), "{bad:?}");
    }
    assert_eq!(mock.request_count(), 1);
    assert_eq!(normalize_uuid(UUID).as_deref(), Some(UUID));
}

#[test]
fn appearance_tolerates_unknown_fields_and_missing_optional_fields() {
    let body = r##"{
      "user": {
        "uuid": "3a870b6c-7b93-40e7-acb4-26f566360637",
        "username": "ThatKawaiiSam",
        "rank": { "id": "NONE", "name": "None", "colorHex": "#FFFFFF", "futureRankField": true },
        "logoColorHex": "#FFFFFF",
        "lunarPlusColorHex": null,
        "equippedBadge": null,
        "cosmetics": [],
        "futureTopLevelField": { "nested": [1, 2, 3] }
      },
      "meta": { "requestId": "abc" }
    }"##;
    let parsed = AppearanceResponse::from_json_str(body).unwrap();
    let user = parsed.user.unwrap();
    assert_eq!(user.rank.id, "NONE");
    assert_eq!(user.rank.color_hex, "#FFFFFF");
    assert_eq!(user.lunar_plus_color_hex, None);
    assert_eq!(user.equipped_badge, None);
    assert!(user.cosmetics.is_empty());

    // Missing fields default rather than failing.
    let minimal = AppearanceResponse::from_json_str(r#"{"user":{"username":"ThatKawaiiSam"}}"#).unwrap();
    let minimal_user = minimal.user.unwrap();
    assert_eq!(minimal_user.username, "ThatKawaiiSam");
    assert_eq!(minimal_user.rank, Rank::default());
}

// ---------------------------------------------------------------------------
// Cache TTL and negative cache
// ---------------------------------------------------------------------------

#[test]
fn positive_cache_holds_for_60_seconds_then_refetches() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, APPEARANCE_200);
    let client = api(mock.clone());

    let t0 = 5_000;
    assert!(client.appearance(UUID, t0).unwrap().is_some());
    // Cached at TTL-1 ms.
    assert!(client.appearance(UUID, t0 + APPEARANCE_CACHE_TTL_MS - 1).unwrap().is_some());
    assert_eq!(mock.request_count(), 1, "cache should suppress the second request");

    // Exactly TTL is stale (mirrors ojbs-core `now - fetched < TTL`).
    mock.push_json(200, APPEARANCE_200);
    assert!(client.appearance(UUID, t0 + APPEARANCE_CACHE_TTL_MS).unwrap().is_some());
    assert_eq!(mock.request_count(), 2);
    assert!(client.cached_appearance(UUID, t0 + APPEARANCE_CACHE_TTL_MS).is_some());
    assert_eq!(client.cached_appearance(UUID, t0 + 2 * APPEARANCE_CACHE_TTL_MS), None);
}

#[test]
fn null_404_is_negative_cached_for_the_same_ttl() {
    let mock = MockHttpTransport::new();
    mock.push_json(404, r#"{"user":null}"#);
    let client = api(mock.clone());

    let t0 = 1_000;
    assert_eq!(client.appearance(UUID, t0), Ok(None));
    assert_eq!(client.appearance(UUID, t0 + APPEARANCE_CACHE_TTL_MS - 1), Ok(None));
    assert_eq!(mock.request_count(), 1, "negative entry must suppress refetch inside TTL");
    assert_eq!(
        client.cached_appearance(UUID, t0 + 1),
        Some(None),
        "negative entry is inspectable"
    );

    mock.push_json(404, r#"{"user":null}"#);
    assert_eq!(client.appearance(UUID, t0 + APPEARANCE_CACHE_TTL_MS), Ok(None));
    assert_eq!(mock.request_count(), 2);
}

#[test]
fn null_on_200_is_also_negative_cached() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"user":null}"#);
    let client = api(mock.clone());
    assert_eq!(client.appearance(UUID, 0), Ok(None));
    assert_eq!(client.appearance(UUID, 1), Ok(None));
    assert_eq!(mock.request_count(), 1);
}

#[test]
fn negative_entry_is_replaced_by_a_later_positive_fetch_after_ttl() {
    let mock = MockHttpTransport::new();
    mock.push_json(404, r#"{"user":null}"#);
    mock.push_json(200, APPEARANCE_200);
    let client = api(mock.clone());

    assert_eq!(client.appearance(UUID, 0), Ok(None));
    assert_eq!(client.appearance(UUID, APPEARANCE_CACHE_TTL_MS).unwrap(), Some(sample_appearance()));
    assert_eq!(mock.request_count(), 2);
}

// ---------------------------------------------------------------------------
// 429 backoff
// ---------------------------------------------------------------------------

#[test]
fn rate_limit_without_retry_after_uses_default_60s_backoff() {
    let mock = MockHttpTransport::new();
    mock.push_response(
        HttpResponse::json(429, r#"{"error":"RATE_LIMITED"}"#),
    );
    let client = api(mock.clone());

    let t0 = 10_000;
    let error = client.appearance(UUID, t0).unwrap_err();
    assert_eq!(
        error,
        ApiError::RateLimited {
            retry_after_ms: DEFAULT_RATE_LIMIT_BACKOFF_MS,
            until_ms: t0 + DEFAULT_RATE_LIMIT_BACKOFF_MS,
        }
    );
    assert_eq!(client.backoff_until_ms(), t0 + DEFAULT_RATE_LIMIT_BACKOFF_MS);
    assert_eq!(client.last_error().as_deref(), Some("HTTP 429 RATE_LIMITED"));

    // Inside the window: fail closed, no transport call.
    let blocked = client.appearance(UUID, t0 + 59_999).unwrap_err();
    assert_eq!(blocked, ApiError::Backoff { until_ms: t0 + DEFAULT_RATE_LIMIT_BACKOFF_MS });
    assert_eq!(mock.request_count(), 1);

    // At the boundary the next request goes out.
    mock.push_json(200, APPEARANCE_200);
    assert!(client.appearance(UUID, t0 + DEFAULT_RATE_LIMIT_BACKOFF_MS).unwrap().is_some());
    assert_eq!(mock.request_count(), 2);
    assert_eq!(client.backoff_until_ms(), 0);
    assert_eq!(client.last_error(), None);
}

#[test]
fn rate_limit_honours_retry_after_and_clamps_it() {
    let mock = MockHttpTransport::new();
    mock.push_response(
        HttpResponse::json(429, r#"{"error":"RATE_LIMITED"}"#).with_header("Retry-After", "2"),
    );
    let client = api(mock.clone());
    let error = client.appearance(UUID, 500).unwrap_err();
    assert_eq!(error, ApiError::RateLimited { retry_after_ms: 2_000, until_ms: 2_500 });
    assert_eq!(
        client.appearance(UUID, 2_499).unwrap_err(),
        ApiError::Backoff { until_ms: 2_500 }
    );
    assert_eq!(mock.request_count(), 1);

    // Huge Retry-After is capped.
    let mock = MockHttpTransport::new();
    mock.push_response(
        HttpResponse::json(429, r#"{"error":"RATE_LIMITED"}"#).with_header("retry-after", "99999999"),
    );
    let client = api(mock.clone());
    let error = client.appearance(UUID, 0).unwrap_err();
    assert_eq!(
        error,
        ApiError::RateLimited {
            retry_after_ms: MAX_RATE_LIMIT_BACKOFF_MS,
            until_ms: MAX_RATE_LIMIT_BACKOFF_MS,
        }
    );

    // Non-numeric Retry-After falls back to default.
    let mock = MockHttpTransport::new();
    mock.push_response(
        HttpResponse::json(429, r#"{"error":"RATE_LIMITED"}"#)
            .with_header("Retry-After", "Wed, 21 Oct 2026 07:28:00 GMT"),
    );
    let client = api(mock.clone());
    let error = client.appearance(UUID, 0).unwrap_err();
    assert_eq!(
        error,
        ApiError::RateLimited {
            retry_after_ms: DEFAULT_RATE_LIMIT_BACKOFF_MS,
            until_ms: DEFAULT_RATE_LIMIT_BACKOFF_MS,
        }
    );
}

#[test]
fn fresh_cache_entry_is_still_served_during_backoff() {
    let mock = MockHttpTransport::new();
    // First UUID succeeds and is cached.
    mock.push_json(200, APPEARANCE_200);
    let client = api(mock.clone());
    assert!(client.appearance(UUID, 0).unwrap().is_some());

    // A different UUID hits 429 and opens the backoff window.
    let other = "0123456789abcdef0123456789abcdef";
    mock.push_json(429, r#"{"error":"RATE_LIMITED"}"#);
    assert!(matches!(client.appearance(other, 1_000).unwrap_err(), ApiError::RateLimited { .. }));

    // The fresh entry for UUID is still served without a network call.
    assert!(client.appearance(UUID, 2_000).unwrap().is_some());
    // The other UUID is blocked without a network call.
    assert!(matches!(client.appearance(other, 2_000).unwrap_err(), ApiError::Backoff { .. }));
    assert_eq!(mock.request_count(), 2);
}

// ---------------------------------------------------------------------------
// Oversize, malformed, transport and HTTP failures
// ---------------------------------------------------------------------------

#[test]
fn oversize_response_is_rejected_fail_closed() {
    let mock = MockHttpTransport::new();
    let mut huge = Vec::with_capacity(MAX_API_RESPONSE_BYTES + 1);
    huge.extend_from_slice(br#"{"user":{"username":""#);
    huge.resize(MAX_API_RESPONSE_BYTES + 1, b'a');
    mock.push_response(HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: huge,
    });
    let client = api(mock.clone());
    assert_eq!(
        client.appearance(UUID, 0),
        Err(ApiError::ResponseTooLarge { limit: MAX_API_RESPONSE_BYTES })
    );
    // Not cached: the next call goes back to the transport (and fails on empty script).
    assert!(matches!(
        client.appearance(UUID, 0),
        Err(ApiError::Transport(_))
    ));
    assert_eq!(mock.request_count(), 2);
}

#[test]
fn malformed_bodies_are_errors_and_never_cached() {
    let bodies: &[&[u8]] = &[
        b"",
        b"not json",
        b"[]",
        b"{}",
        br#"{"user":42}"#,
        br#"{"user":{"username":["wrong"]}}"#,
        b"\xff\xfe\x00",
    ];
    for body in bodies {
        let mock = MockHttpTransport::new();
        mock.push_response(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: body.to_vec(),
        });
        let client = api(mock.clone());
        let error = client.appearance(UUID, 0).unwrap_err();
        assert!(
            matches!(error, ApiError::MalformedResponse(_)),
            "body {:?} gave {error:?}",
            String::from_utf8_lossy(body)
        );
        assert_eq!(client.cached_appearance(UUID, 0), None);
        assert_eq!(mock.request_count(), 1);
    }

    // 404 with anything but {"user":null} is malformed.
    for body in [&b""[..], b"not json", b"{}", br#"{"user":{"username":"x"}}"#] {
        let mock = MockHttpTransport::new();
        mock.push_response(HttpResponse {
            status: 404,
            headers: Vec::new(),
            body: body.to_vec(),
        });
        let client = api(mock.clone());
        assert!(
            matches!(client.appearance(UUID, 0), Err(ApiError::MalformedResponse(_))),
            "404 body {:?}",
            String::from_utf8_lossy(body)
        );
        assert_eq!(client.cached_appearance(UUID, 0), None);
    }
}

#[test]
fn transport_failure_is_wrapped_and_not_cached() {
    let mock = MockHttpTransport::new();
    mock.push_error(TransportError::new("connection refused"));
    let client = api(mock.clone());
    assert_eq!(
        client.appearance(UUID, 0),
        Err(ApiError::Transport("connection refused".to_string()))
    );
    assert_eq!(client.cached_appearance(UUID, 0), None);
}

#[test]
fn unexpected_statuses_map_to_typed_errors() {
    let mock = MockHttpTransport::new();
    mock.push_json(500, r#"{"error":"INTERNAL"}"#);
    mock.push_json(403, r#"{"error":"FORBIDDEN"}"#);
    mock.push_json(401, r#"{"error":"UNAUTHORIZED"}"#);
    mock.push_json(400, r#"{"error":"BAD_REQUEST"}"#);
    mock.push_json(302, "");
    let client = api(mock.clone());

    assert_eq!(client.appearance(UUID, 0), Err(ApiError::ServerError { status: 500 }));
    assert_eq!(
        client.appearance(UUID, 0),
        Err(ApiError::Http { status: 403, error_code: Some("FORBIDDEN".to_string()) })
    );
    assert_eq!(client.appearance(UUID, 0), Err(ApiError::Unauthorized));
    assert_eq!(
        client.appearance(UUID, 0),
        Err(ApiError::Http { status: 400, error_code: Some("BAD_REQUEST".to_string()) })
    );
    assert_eq!(client.appearance(UUID, 0), Err(ApiError::Http { status: 302, error_code: None }));
    assert_eq!(client.cached_appearance(UUID, 0), None);
}

#[test]
fn base_url_override_builds_urls_and_dev_constant_is_valid() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, APPEARANCE_200);
    let client = LunarApi::with_base_url(mock.clone(), "http://127.0.0.1:8080/").unwrap();
    assert_eq!(client.base_url(), "http://127.0.0.1:8080");
    client.appearance(UUID, 0).unwrap();
    assert_eq!(
        mock.requests()[0].url,
        format!("http://127.0.0.1:8080/v1/user/{UUID}/appearance")
    );

    let mock = MockHttpTransport::new();
    let dev = LunarApi::with_base_url(mock, ojbs_accounts::lunar_api::API_BASE_DEV).unwrap();
    assert_eq!(dev.base_url(), "https://api.lunarclientdev.com");

    for bad in ["", "ftp://x", "ws://127.0.0.1:1", "https://x/y?a=1", "https://a b"] {
        assert!(matches!(
            LunarApi::with_base_url(MockHttpTransport::new(), bad),
            Err(ApiError::InvalidBaseUrl(_))
        ));
    }
}

// ---------------------------------------------------------------------------
// Partner bearer endpoints: grant / revoke
// ---------------------------------------------------------------------------

#[test]
fn grant_cosmetics_success_request_shape_and_parsing() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"granted":[101,102]}"#);
    let client = api(mock.clone());
    let request = GrantCosmeticsRequest::new(vec![101, 102], "Creator code reward")
        .with_duration("P7D");

    let response = client
        .grant_cosmetics(UUID_COMPACT_UPPER, &request, Some("partner-key-123"), 1_000)
        .unwrap();
    assert_eq!(response, GrantCosmeticsResponse { granted: vec![101, 102] });

    let sent = mock.requests();
    assert_eq!(sent.len(), 1);
    let http = &sent[0];
    assert_eq!(http.method, HttpMethod::Post);
    assert_eq!(http.url, format!("{API_BASE}/v1/user/{UUID}/cosmetics"));
    assert!(http.headers.iter().any(|(n, v)| n == "Authorization" && v == "Bearer partner-key-123"));
    assert!(http.headers.iter().any(|(n, v)| n == "Content-Type" && v == "application/json"));
    let body = http.body.as_deref().unwrap();
    let body_json: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        body_json,
        serde_json::json!({
            "cosmeticIds": [101, 102],
            "reason": "Creator code reward",
            "duration": "P7D"
        })
    );
    // The round-trip typed form matches.
    let decoded: GrantCosmeticsRequest = serde_json::from_str(body).unwrap();
    assert_eq!(decoded, request);
    // Debug does not leak the bearer key.
    assert!(!format!("{http:?}").contains("partner-key-123"));
}

#[test]
fn grant_without_duration_omits_the_field() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"granted":[7]}"#);
    let client = api(mock.clone());
    let request = GrantCosmeticsRequest::new(vec![7], "Event prize");
    let response = client.grant_cosmetics(UUID, &request, Some("key"), 0).unwrap();
    assert_eq!(response.granted, vec![7]);
    let body: serde_json::Value =
        serde_json::from_str(mock.requests()[0].body.as_deref().unwrap()).unwrap();
    assert!(body.get("duration").is_none());
    assert_eq!(
        body,
        serde_json::json!({"cosmeticIds": [7], "reason": "Event prize"})
    );
}

#[test]
fn grant_errors_map_to_schema_variants() {
    // 400 COSMETICS_NOT_GRANTABLE with ids
    let mock = MockHttpTransport::new();
    mock.push_json(400, r#"{"error":"COSMETICS_NOT_GRANTABLE","cosmeticIds":[3,4]}"#);
    let client = api(mock.clone());
    let req = GrantCosmeticsRequest::new(vec![3, 4], "test");
    assert_eq!(
        client.grant_cosmetics(UUID, &req, Some("key"), 0),
        Err(ApiError::CosmeticsNotGrantable { cosmetic_ids: vec![3, 4] })
    );

    // 400 missing cosmeticIds is malformed.
    let mock = MockHttpTransport::new();
    mock.push_json(400, r#"{"error":"COSMETICS_NOT_GRANTABLE"}"#);
    let client = api(mock.clone());
    assert!(matches!(
        client.grant_cosmetics(UUID, &req, Some("key"), 0),
        Err(ApiError::MalformedResponse(_))
    ));

    // 401, 404, 429, 500
    let mock = MockHttpTransport::new();
    mock.push_json(401, r#"{"error":"UNAUTHORIZED"}"#);
    mock.push_json(404, r#"{"error":"PLAYER_NOT_FOUND"}"#);
    mock.push_response(HttpResponse::json(429, r#"{"error":"RATE_LIMITED"}"#).with_header("Retry-After", "5"));
    mock.push_json(500, r#"{"error":"INTERNAL"}"#);
    let client = api(mock.clone());
    assert_eq!(client.grant_cosmetics(UUID, &req, Some("key"), 0), Err(ApiError::Unauthorized));
    assert_eq!(client.grant_cosmetics(UUID, &req, Some("key"), 0), Err(ApiError::PlayerNotFound));
    assert_eq!(
        client.grant_cosmetics(UUID, &req, Some("key"), 1_000),
        Err(ApiError::RateLimited { retry_after_ms: 5_000, until_ms: 6_000 })
    );
    // 429 backoff blocks the next grant call before the transport.
    let before = mock.request_count();
    assert_eq!(
        client.grant_cosmetics(UUID, &req, Some("key"), 1_500),
        Err(ApiError::Backoff { until_ms: 6_000 })
    );
    assert_eq!(mock.request_count(), before);
    // After the window, the 500 goes out.
    assert_eq!(
        client.grant_cosmetics(UUID, &req, Some("key"), 6_000),
        Err(ApiError::ServerError { status: 500 })
    );
    assert_eq!(mock.request_count(), before + 1);
}

#[test]
fn revoke_cosmetics_success_and_errors() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"revoked":[9,10]}"#);
    let client = api(mock.clone());
    let request = RevokeCosmeticsRequest::new(vec![9, 10], "Revoked by partner");

    let response = client
        .revoke_cosmetics(UUID, &request, Some("partner-key"), 100)
        .unwrap();
    assert_eq!(response, RevokeCosmeticsResponse { revoked: vec![9, 10] });

    let http = &mock.requests()[0];
    assert_eq!(http.method, HttpMethod::Delete);
    assert_eq!(http.url, format!("{API_BASE}/v1/user/{UUID}/cosmetics"));
    assert!(http.headers.iter().any(|(n, v)| n == "Authorization" && v == "Bearer partner-key"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(http.body.as_deref().unwrap()).unwrap(),
        serde_json::json!({"cosmeticIds": [9, 10], "reason": "Revoked by partner"})
    );

    // 401 / 429
    let mock = MockHttpTransport::new();
    mock.push_json(401, r#"{"error":"UNAUTHORIZED"}"#);
    mock.push_json(429, r#"{"error":"RATE_LIMITED"}"#);
    let client = api(mock.clone());
    assert_eq!(client.revoke_cosmetics(UUID, &request, Some("key"), 0), Err(ApiError::Unauthorized));
    assert_eq!(
        client.revoke_cosmetics(UUID, &request, Some("key"), 0),
        Err(ApiError::RateLimited {
            retry_after_ms: DEFAULT_RATE_LIMIT_BACKOFF_MS,
            until_ms: DEFAULT_RATE_LIMIT_BACKOFF_MS,
        })
    );
    // 200 with missing `revoked` is malformed and does not clear the backoff.
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"granted":[1]}"#);
    let client = api(mock.clone());
    assert!(matches!(
        client.revoke_cosmetics(UUID, &request, Some("key"), 0),
        Err(ApiError::MalformedResponse(_))
    ));
}

#[test]
fn partner_endpoints_fail_closed_without_a_valid_token() {
    let mock = MockHttpTransport::new();
    let client = api(mock.clone());
    let grant = GrantCosmeticsRequest::new(vec![1], "reason");
    let revoke = RevokeCosmeticsRequest::new(vec![1], "reason");

    assert_eq!(client.grant_cosmetics(UUID, &grant, None, 0), Err(ApiError::MissingToken));
    assert_eq!(client.revoke_cosmetics(UUID, &revoke, None, 0), Err(ApiError::MissingToken));

    for bad in ["", "bad token", "line\r\nInjected: 1", &"x".repeat(MAX_API_RESPONSE_BYTES + 1)] {
        assert!(
            matches!(client.grant_cosmetics(UUID, &grant, Some(bad), 0), Err(ApiError::InvalidToken(_))),
            "{bad:?}"
        );
    }
    assert_eq!(mock.request_count(), 0, "invalid auth must never reach the transport");

    // UUID validation also precedes the transport.
    assert_eq!(
        client.grant_cosmetics("bad", &grant, Some("key"), 0),
        Err(ApiError::InvalidUuid)
    );
    assert_eq!(mock.request_count(), 0);
}

#[test]
fn partner_requests_validate_schema_bounds_before_network() {
    let mock = MockHttpTransport::new();
    let client = api(mock.clone());

    let too_many: Vec<i64> = (1..=(MAX_COSMETIC_IDS as i64 + 1)).collect();
    let invalid_grants = [
        GrantCosmeticsRequest::new(vec![], "reason"),
        GrantCosmeticsRequest::new(vec![0], "reason"),
        GrantCosmeticsRequest::new(vec![-1], "reason"),
        GrantCosmeticsRequest::new(too_many.clone(), "reason"),
        GrantCosmeticsRequest::new(vec![1], ""),
        GrantCosmeticsRequest::new(vec![1], "a".repeat(257)),
    ];
    for request in &invalid_grants {
        assert!(
            matches!(
                client.grant_cosmetics(UUID, request, Some("key"), 0),
                Err(ApiError::InvalidRequest(_))
            ),
            "{request:?}"
        );
    }

    for bad_duration in ["", "P", "PT", "7D", "P7X", "P7D ", &"P1D".repeat(40)] {
        let request = GrantCosmeticsRequest::new(vec![1], "reason").with_duration(bad_duration);
        assert!(
            matches!(
                client.grant_cosmetics(UUID, &request, Some("key"), 0),
                Err(ApiError::InvalidRequest(_))
            ),
            "{bad_duration:?}"
        );
    }

    let invalid_revokes = [
        RevokeCosmeticsRequest::new(vec![], "reason"),
        RevokeCosmeticsRequest::new(vec![0], "reason"),
        RevokeCosmeticsRequest::new(too_many, "reason"),
        RevokeCosmeticsRequest::new(vec![1], ""),
        RevokeCosmeticsRequest::new(vec![1], "a".repeat(257)),
    ];
    for request in &invalid_revokes {
        assert!(
            matches!(
                client.revoke_cosmetics(UUID, request, Some("key"), 0),
                Err(ApiError::InvalidRequest(_))
            ),
            "{request:?}"
        );
    }
    assert_eq!(mock.request_count(), 0, "validation failures must not hit the transport");

    // Boundary values are accepted and reach the transport.
    let max_reason = "a".repeat(256);
    let max_ids: Vec<i64> = (1..=MAX_COSMETIC_IDS as i64).collect();
    mock.push_json(200, r#"{"granted":[1]}"#);
    let ok_grant = GrantCosmeticsRequest::new(max_ids.clone(), max_reason.clone())
        .with_duration("PT12H");
    assert!(client.grant_cosmetics(UUID, &ok_grant, Some("key"), 0).is_ok());
    mock.push_json(200, r#"{"revoked":[1]}"#);
    let ok_revoke = RevokeCosmeticsRequest::new(max_ids, max_reason);
    assert!(client.revoke_cosmetics(UUID, &ok_revoke, Some("key"), 0).is_ok());
    assert_eq!(mock.request_count(), 2);
    assert!(is_iso8601_duration("PT12H"));
}

#[test]
fn partner_malformed_success_bodies_fail_closed() {
    let grant = GrantCosmeticsRequest::new(vec![1], "reason");
    let revoke = RevokeCosmeticsRequest::new(vec![1], "reason");
    let cases = [
        ("", "grant"),
        ("not json", "grant"),
        ("{}", "grant"),
        (r#"{"granted":"nope"}"#, "grant"),
        (r#"{"granted":[1,"x"]}"#, "grant"),
        ("[]", "revoke"),
        (r#"{"revoked":[1.5]}"#, "revoke"),
        (r#"{"revoked":{}}"#, "revoke"),
    ];
    for (body, kind) in cases {
        let mock = MockHttpTransport::new();
        mock.push_json(200, body);
        let client = api(mock.clone());
        let result = if kind == "grant" {
            client.grant_cosmetics(UUID, &grant, Some("key"), 0).map(|_| ())
        } else {
            client.revoke_cosmetics(UUID, &revoke, Some("key"), 0).map(|_| ())
        };
        assert!(
            matches!(result, Err(ApiError::MalformedResponse(_))),
            "{kind} body {body:?} gave {result:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Serde round-trips for every documented schema type and endpoint
// ---------------------------------------------------------------------------

#[test]
fn documented_schema_types_round_trip_through_fixture_json() {
    // GET appearance 200
    let appearance: AppearanceResponse = serde_json::from_str(APPEARANCE_200).unwrap();
    assert_eq!(appearance.user.as_ref(), Some(&sample_appearance()));
    let serialized = serde_json::to_string(&appearance).unwrap();
    let reparsed: AppearanceResponse = serde_json::from_str(&serialized).unwrap();
    assert_eq!(reparsed, appearance);
    assert_eq!(
        serde_json::to_value(appearance.user.unwrap()).unwrap(),
        serde_json::json!({
            "uuid": UUID,
            "username": "ThatKawaiiSam",
            "rank": {"id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF"},
            "logoColorHex": "#55FFFF",
            "lunarPlusColorHex": "#FFAA00",
            "equippedBadge": {"id": 1, "name": "Trophy", "imageUrl": BADGE_URL},
            "cosmetics": [{"id": 42, "name": "Cloak", "category": "cloak", "imageUrl": BADGE_URL}]
        })
    );

    // GET appearance 404 {"user": null}
    let null_response: AppearanceResponse = serde_json::from_str(r#"{"user":null}"#).unwrap();
    assert_eq!(null_response, AppearanceResponse { user: None });
    assert_eq!(serde_json::to_string(&null_response).unwrap(), r#"{"user":null}"#);

    // 429 body
    let rate_limited: RateLimitedBody = serde_json::from_str(r#"{"error":"RATE_LIMITED"}"#).unwrap();
    assert_eq!(rate_limited.error, "RATE_LIMITED");
    assert_eq!(serde_json::to_string(&rate_limited).unwrap(), r#"{"error":"RATE_LIMITED"}"#);

    // POST /cosmetics request (schema example duration P7D) and response
    let grant_request: GrantCosmeticsRequest =
        serde_json::from_str(r#"{"cosmeticIds":[1,2],"reason":"Creator reward","duration":"P7D"}"#)
            .unwrap();
    assert_eq!(grant_request, GrantCosmeticsRequest::new(vec![1, 2], "Creator reward").with_duration("P7D"));
    assert_eq!(
        serde_json::to_string(&grant_request).unwrap(),
        r#"{"cosmeticIds":[1,2],"reason":"Creator reward","duration":"P7D"}"#
    );
    let grant_response: GrantCosmeticsResponse = serde_json::from_str(r#"{"granted":[1,2]}"#).unwrap();
    assert_eq!(grant_response.granted, vec![1, 2]);
    assert_eq!(serde_json::to_string(&grant_response).unwrap(), r#"{"granted":[1,2]}"#);

    // 400 COSMETICS_NOT_GRANTABLE body
    let grant_error: ojbs_accounts::lunar_api::ApiErrorBody =
        serde_json::from_str(r#"{"error":"COSMETICS_NOT_GRANTABLE","cosmeticIds":[3,4]}"#).unwrap();
    assert_eq!(grant_error.error.as_deref(), Some("COSMETICS_NOT_GRANTABLE"));
    assert_eq!(grant_error.cosmetic_ids, vec![3, 4]);

    // DELETE /cosmetics request and response
    let revoke_request: RevokeCosmeticsRequest =
        serde_json::from_str(r#"{"cosmeticIds":[1,2],"reason":"Revoked"}"#).unwrap();
    assert_eq!(revoke_request, RevokeCosmeticsRequest::new(vec![1, 2], "Revoked"));
    assert_eq!(
        serde_json::to_string(&revoke_request).unwrap(),
        r#"{"cosmeticIds":[1,2],"reason":"Revoked"}"#
    );
    let revoke_response: RevokeCosmeticsResponse =
        serde_json::from_str(r#"{"revoked":[1,2]}"#).unwrap();
    assert_eq!(revoke_response.revoked, vec![1, 2]);
    assert_eq!(serde_json::to_string(&revoke_response).unwrap(), r#"{"revoked":[1,2]}"#);
}

#[test]
fn mock_transport_records_requests_and_fails_closed_when_unscripted() {
    let mock = MockHttpTransport::new();
    assert_eq!(mock.pending(), 0);
    let client = api(mock.clone());
    let error = client.appearance(UUID, 0).unwrap_err();
    assert!(matches!(error, ApiError::Transport(_)));
    assert_eq!(mock.request_count(), 1);
    // A direct transport call with nothing scripted errors too.
    let request = ojbs_accounts::lunar_api::HttpRequest {
        method: HttpMethod::Get,
        url: "https://example.invalid".to_string(),
        headers: Vec::new(),
        body: None,
    };
    assert!(mock.execute(&request).is_err());
}
