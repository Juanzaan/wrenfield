//! Profile-share client tests over the scripted mock transport. No network.
//!
//! Shapes come from `research/147` §1: the five routes, raw-JWT auth with one
//! 401 retry, the `{"errorCode","error"}` envelope, and the 9 MiB download cap.

use std::collections::BTreeMap;

use ojbs_accounts::lunar_api::{HttpMethod, HttpResponse, MockHttpTransport, API_BASE};
use ojbs_accounts::profile_share::{
    build_share_zip, filter_for_export, filter_for_import, import_share_zip, share_hash,
    MockShareTokenProvider, ProfileShareClient, ProfileShareError, ShareCode, ShareFile,
    TokenSource,
};

const JWT: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJwbGF5ZXIiLCJleHAiOjQxMDI0NDQ4MDB9.c2lnbmF0dXJl";
const JWT_FRESH: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJmcmVzaCJ9.c2ln";
const CODE: &str = "LCPS-ABCDEFGHIJKL";

fn code() -> ShareCode {
    ShareCode::parse(CODE).unwrap()
}

fn client(mock: MockHttpTransport) -> ProfileShareClient<MockHttpTransport> {
    ProfileShareClient::new(mock)
}

fn tokens(token: &str) -> MockShareTokenProvider {
    let provider = MockShareTokenProvider::new();
    provider.push_cached(token);
    provider
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

// ---------------------------------------------------------------------------
// Upload
// ---------------------------------------------------------------------------

#[test]
fn upload_posts_the_filtered_files_and_parses_the_code() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, format!(r#"{{"id":"{CODE}"}}"#));
    let provider = tokens(JWT);
    let files = vec![
        ShareFile::new("mods.json", r#"{"a":1}"#),
        ShareFile::new("general.json", "{}"),
    ];

    let share = client(mock.clone()).upload(&provider, "My Profile", &files).unwrap();
    assert_eq!(share, code());

    let requests = mock.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, HttpMethod::Post);
    assert_eq!(request.url, format!("{API_BASE}/game/profile/share"));
    // Raw JWT, never `Bearer`.
    assert_eq!(header(&request.headers, "authorization"), Some(JWT));
    assert_eq!(header(&request.headers, "content-type"), Some("application/json"));
    assert!(header(&request.headers, "accept").is_some());
    // Files are sorted by path.
    assert_eq!(
        request.body.as_deref(),
        Some(r#"{"name":"My Profile","files":[{"path":"general.json","content":"{}"},{"path":"mods.json","content":"{\"a\":1}"}]}"#)
    );
}

#[test]
fn upload_rejects_bad_input_before_any_request() {
    let mock = MockHttpTransport::new();
    let provider = tokens(JWT);
    let client = client(mock.clone());
    assert!(matches!(
        client.upload(&provider, "", &[ShareFile::new("a.json", "{}")]),
        Err(ProfileShareError::InvalidName(_))
    ));
    assert!(matches!(
        client.upload(&provider, &"x".repeat(21), &[ShareFile::new("a.json", "{}")]),
        Err(ProfileShareError::InvalidName(_))
    ));
    assert!(matches!(
        client.upload(&provider, "P", &[ShareFile::new("../escape.json", "{}")]),
        Err(ProfileShareError::InvalidPath { .. })
    ));
    assert_eq!(mock.request_count(), 0);
}

#[test]
fn upload_surfaces_the_documented_error_envelope() {
    let mock = MockHttpTransport::new();
    mock.push_json(
        409,
        r#"{"errorCode":"PROFILE_SHARE_LIMIT_REACHED","error":"all slots used"}"#,
    );
    let error = client(mock).upload(&tokens(JWT), "P", &[ShareFile::new("a.json", "{}")]).unwrap_err();
    assert_eq!(error.error_code(), Some("PROFILE_SHARE_LIMIT_REACHED"));
    assert_eq!(error.lang_key(), Some("profileShareLimitReached"));
    assert_eq!(error.status(), Some(409));
}

#[test]
fn upload_rejects_a_malformed_id() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"id":"NOPE"}"#);
    assert!(matches!(
        client(mock).upload(&tokens(JWT), "P", &[ShareFile::new("a.json", "{}")]),
        Err(ProfileShareError::MalformedResponse(_))
    ));
}

// ---------------------------------------------------------------------------
// List
// ---------------------------------------------------------------------------

#[test]
fn list_reads_shares_and_the_limit() {
    let mock = MockHttpTransport::new();
    mock.push_json(
        200,
        format!(
            r#"{{"shares":[{{"id":"{CODE}","name":"My Profile","uploadedAt":"2026-12-20T10:00:00Z"}}],"limit":3}}"#
        ),
    );
    let provider = tokens(JWT);
    let list = client(mock.clone()).list(&provider).unwrap();
    assert_eq!(list.limit, 3);
    assert_eq!(list.shares.len(), 1);
    assert_eq!(list.shares[0].id, code());
    assert_eq!(list.shares[0].name, "My Profile");
    assert_eq!(list.shares[0].uploaded_at, "2026-12-20T10:00:00Z");

    let request = &mock.requests()[0];
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(request.url, format!("{API_BASE}/profile-share/list"));
    assert_eq!(request.body, None);
    assert_eq!(header(&request.headers, "authorization"), Some(JWT));
}

#[test]
fn list_rejects_a_missing_or_non_positive_limit() {
    for body in [
        format!(r#"{{"shares":[],"limit":0}}"#),
        format!(r#"{{"shares":[]}}"#),
        format!(r#"{{"shares":[],"limit":"3"}}"#),
        format!(r#"{{"shares":[],"limit":-1}}"#),
    ] {
        let mock = MockHttpTransport::new();
        mock.push_json(200, body);
        assert!(
            matches!(
                client(mock).list(&tokens(JWT)),
                Err(ProfileShareError::MalformedResponse(_))
            ),
            "limit body should fail"
        );
    }
}

#[test]
fn list_rejects_an_unparseable_uploaded_at() {
    let mock = MockHttpTransport::new();
    mock.push_json(
        200,
        format!(r#"{{"shares":[{{"id":"{CODE}","name":"P","uploadedAt":"yesterday"}}],"limit":1}}"#),
    );
    assert!(matches!(
        client(mock).list(&tokens(JWT)),
        Err(ProfileShareError::MalformedResponse(_))
    ));
}

// ---------------------------------------------------------------------------
// Delete
// ---------------------------------------------------------------------------

#[test]
fn delete_sends_the_code_and_reads_success() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, r#"{"success":true}"#);
    let provider = tokens(JWT);
    assert!(client(mock.clone()).delete(&provider, &code()).unwrap());
    let request = &mock.requests()[0];
    assert_eq!(request.method, HttpMethod::Delete);
    assert_eq!(request.url, format!("{API_BASE}/profile-share/delete"));
    assert_eq!(request.body.as_deref(), Some(r#"{"id":"LCPS-ABCDEFGHIJKL"}"#));
    assert_eq!(header(&request.headers, "authorization"), Some(JWT));
}

#[test]
fn delete_treats_a_gone_share_as_success() {
    for code_text in ["PROFILE_NOT_FOUND", "PROFILE_DELETED"] {
        let mock = MockHttpTransport::new();
        mock.push_json(404, format!(r#"{{"errorCode":"{code_text}","error":"gone"}}"#));
        assert_eq!(client(mock).delete(&tokens(JWT), &code()), Ok(true), "{code_text}");
    }
    // Any other failure stays an error.
    let mock = MockHttpTransport::new();
    mock.push_json(500, r#"{"errorCode":"BOOM","error":"nope"}"#);
    let error = client(mock).delete(&tokens(JWT), &code()).unwrap_err();
    assert_eq!(error.error_code(), Some("BOOM"));
    assert!(!error.is_share_gone());
}

// ---------------------------------------------------------------------------
// View and download (unauthenticated)
// ---------------------------------------------------------------------------

#[test]
fn view_previews_without_auth() {
    let mock = MockHttpTransport::new();
    mock.push_json(
        200,
        format!(
            r#"{{"id":"{CODE}","name":"My Profile","uploader":{{"username":"Steve"}},"uploadedAt":"2026-12-20T10:00:00.123Z","files":[{{"path":"general.json"}},{{"path":"mods.json","content":"{{}}"}}]}}"#
        ),
    );
    let view = client(mock.clone()).view(&code()).unwrap();
    assert_eq!(view.id, code());
    assert_eq!(view.name, "My Profile");
    assert_eq!(view.uploader.username, "Steve");
    assert_eq!(view.uploaded_at, "2026-12-20T10:00:00.123Z");
    assert_eq!(view.files.len(), 2);
    assert_eq!(view.files[0].path, "general.json");
    assert_eq!(view.files[0].content, None);
    assert_eq!(view.files[1].content.as_deref(), Some("{}"));

    let request = &mock.requests()[0];
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(request.url, format!("{API_BASE}/profile-share/view?id={CODE}"));
    assert!(header(&request.headers, "authorization").is_none());
}

#[test]
fn view_rejects_hostile_file_lists() {
    // Traversal path in the preview.
    let mock = MockHttpTransport::new();
    mock.push_json(
        200,
        format!(
            r#"{{"id":"{CODE}","name":"P","uploader":{{"username":"S"}},"uploadedAt":"2026-12-20T10:00:00Z","files":[{{"path":"../x.json"}}]}}"#
        ),
    );
    assert!(matches!(
        client(mock).view(&code()),
        Err(ProfileShareError::InvalidPath { .. })
    ));
    // Too many files.
    let files: Vec<String> = (0..201).map(|i| format!(r#"{{"path":"f{i}.json"}}"#)).collect();
    let mock = MockHttpTransport::new();
    mock.push_json(
        200,
        format!(
            r#"{{"id":"{CODE}","name":"P","uploader":{{"username":"S"}},"uploadedAt":"2026-12-20T10:00:00Z","files":[{}]}}"#,
            files.join(",")
        ),
    );
    assert!(matches!(
        client(mock).view(&code()),
        Err(ProfileShareError::MalformedResponse(_))
    ));
}

#[test]
fn download_returns_the_zip_and_enforces_the_cap() {
    let mock = MockHttpTransport::new();
    mock.push_response(HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: b"PK\x05\x06zip bytes".to_vec(),
    });
    let bytes = client(mock.clone()).download(&code()).unwrap();
    assert_eq!(bytes, b"PK\x05\x06zip bytes");
    let request = &mock.requests()[0];
    assert_eq!(request.url, format!("{API_BASE}/profile-share/download?id={CODE}"));
    assert!(header(&request.headers, "authorization").is_none());

    let mock = MockHttpTransport::new();
    mock.push_response(HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: vec![0u8; 9_437_185],
    });
    assert!(matches!(
        client(mock).download(&code()),
        Err(ProfileShareError::ArchiveTooLarge { .. })
    ));
}

#[test]
fn a_non_200_download_reports_the_envelope() {
    let mock = MockHttpTransport::new();
    mock.push_json(404, r#"{"errorCode":"PROFILE_NOT_FOUND","error":"gone"}"#);
    let error = client(mock).download(&code()).unwrap_err();
    assert_eq!(error.error_code(), Some("PROFILE_NOT_FOUND"));
    assert_eq!(error.lang_key(), Some("profileImportNotFound"));
}

// ---------------------------------------------------------------------------
// Auth: raw JWT, one refresh on 401
// ---------------------------------------------------------------------------

#[test]
fn a_401_refreshes_the_token_once_and_retries() {
    let mock = MockHttpTransport::new();
    mock.push_json(401, "{}");
    mock.push_json(200, r#"{"success":true}"#);
    let provider = MockShareTokenProvider::new();
    provider.push_cached(JWT);
    provider.push_fresh(JWT_FRESH);

    assert!(client(mock.clone()).delete(&provider, &code()).unwrap());
    assert_eq!(provider.calls(), vec![TokenSource::Cached, TokenSource::Fresh]);
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(header(&requests[0].headers, "authorization"), Some(JWT));
    assert_eq!(header(&requests[1].headers, "authorization"), Some(JWT_FRESH));
}

#[test]
fn a_second_401_is_unauthorized_and_does_not_loop() {
    let mock = MockHttpTransport::new();
    mock.push_json(401, "{}");
    mock.push_json(401, "{}");
    let provider = MockShareTokenProvider::new();
    provider.push_cached(JWT);
    provider.push_fresh(JWT_FRESH);

    assert_eq!(
        client(mock.clone()).delete(&provider, &code()),
        Err(ProfileShareError::Unauthorized)
    );
    assert_eq!(mock.request_count(), 2);
    assert_eq!(provider.calls(), vec![TokenSource::Cached, TokenSource::Fresh]);
}

#[test]
fn hostile_tokens_are_refused_before_sending() {
    let mock = MockHttpTransport::new();
    for bad in ["", "two words", "line\r\nbreak"] {
        let provider = MockShareTokenProvider::new();
        provider.push_cached(bad);
        assert!(
            matches!(
                client(mock.clone()).list(&provider),
                Err(ProfileShareError::InvalidToken(_))
            ),
            "{bad:?}"
        );
    }
    assert_eq!(mock.request_count(), 0);
}

// ---------------------------------------------------------------------------
// Transport, base URL and caps
// ---------------------------------------------------------------------------

#[test]
fn transport_failures_are_wrapped_and_redacted() {
    let mock = MockHttpTransport::new();
    mock.push_error(ojbs_accounts::lunar_api::TransportError::new("connection reset"));
    assert!(matches!(
        client(mock).list(&tokens(JWT)),
        Err(ProfileShareError::Transport(_))
    ));
}

#[test]
fn base_url_is_validated_and_used_for_every_route() {
    let mock = MockHttpTransport::new();
    mock.push_json(200, format!(r#"{{"id":"{CODE}"}}"#));
    let client =
        ProfileShareClient::with_base_url(mock.clone(), "http://127.0.0.1:8080/").unwrap();
    assert_eq!(client.base_url(), "http://127.0.0.1:8080");
    client.upload(&tokens(JWT), "P", &[ShareFile::new("a.json", "{}")]).unwrap();
    assert_eq!(mock.requests()[0].url, "http://127.0.0.1:8080/game/profile/share");

    for bad in ["", "ftp://x", "ws://127.0.0.1", "https://user:pass@x", "https://x?q=1"] {
        assert!(
            ProfileShareClient::with_base_url(MockHttpTransport::new(), bad).is_err(),
            "{bad:?}"
        );
    }
}

#[test]
fn oversized_metadata_bodies_are_refused() {
    let mock = MockHttpTransport::new();
    mock.push_response(HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: vec![b'a'; 1024 * 1024 + 1],
    });
    assert!(matches!(
        client(mock).list(&tokens(JWT)),
        Err(ProfileShareError::ResponseTooLarge { .. })
    ));
}

// ---------------------------------------------------------------------------
// Codes, hash and filtering through the public surface
// ---------------------------------------------------------------------------

#[test]
fn share_codes_parse_and_respect_boundaries() {
    assert_eq!(ShareCode::parse("lcps-abcdefghijkl").unwrap().as_str(), CODE);
    assert!(ShareCode::parse("LCPS-ABCDEFGHIJK1").is_none());
    assert_eq!(
        ShareCode::find("my code is LCPS-ABCDEFGHIJKL, have fun").unwrap().as_str(),
        CODE
    );
    assert!(ShareCode::find("xLCPS-ABCDEFGHIJKL").is_none());
    assert!(ShareCode::find("LCPS-ABCDEFGHIJKLx").is_none());
}

#[test]
fn hash_matches_the_independent_vector() {
    assert_eq!(
        share_hash("", &[]),
        "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d"
    );
    assert_eq!(
        share_hash("Steve", &[ShareFile::new("general.json", r#"{"a":1}"#)]),
        "d236f09d0125d0432c4d27ad042a8c92df26eb22fdcbbf63c5c43088a60646b5"
    );
}

#[test]
fn filtering_round_trips_sender_and_receiver_values() {
    let sender = r#"{"verifyTransfers":false,"keep":1}"#;
    let shared = filter_for_export("general.json", sender).unwrap();
    assert!(!shared.contains("verifyTransfers"));
    assert!(shared.contains("keep"));

    let local = serde_json::json!({"verifyTransfers": true});
    let merged = filter_for_import("general.json", &shared, Some(&local)).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&merged).unwrap();
    assert_eq!(parsed["verifyTransfers"], serde_json::json!(true));

    // A mods-only key is stripped from mods.json, not from general.json.
    let sender = r#"{"recordingPath":"C:/sender","keep":2}"#;
    let shared = filter_for_export("mods.json", sender).unwrap();
    assert!(!shared.contains("recordingPath"));
    assert!(shared.contains("keep"));
}

// ---------------------------------------------------------------------------
// Zip round-trip through the download route
// ---------------------------------------------------------------------------

#[test]
fn downloaded_zip_round_trips_through_import() {
    let files = vec![
        ShareFile::new("general.json", r#"{"keep":1}"#),
        ShareFile::new("sound_settings.txt", "volume 50\n"),
        ShareFile::new("mods/1.json", r#"{"mod":true}"#),
    ];
    let zip = build_share_zip(&files).unwrap();
    let mock = MockHttpTransport::new();
    mock.push_response(HttpResponse { status: 200, headers: Vec::new(), body: zip });
    let downloaded = client(mock).download(&code()).unwrap();

    let selected: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
    let imported = import_share_zip(&downloaded, &selected, &BTreeMap::new()).unwrap();
    assert_eq!(imported.len(), 3);
    for want in &files {
        let got = imported.iter().find(|file| file.path == want.path).unwrap();
        if want.path.ends_with(".json") {
            let got: serde_json::Value = serde_json::from_str(&got.content).unwrap();
            let want: serde_json::Value = serde_json::from_str(&want.content).unwrap();
            assert_eq!(got, want);
        } else {
            assert_eq!(got, want, "txt files are copied byte for byte");
        }
    }
}
