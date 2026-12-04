//! A walk of the committed `openapi.json`: every operation is one rule 4.6.1 lists, every error response
//! has the shared shape, and every route outside the public list refuses a request without a session.

use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, ORIGIN};
use axum::http::{Method, Request, StatusCode};
use serde_json::Value;
use sqlx::PgPool;

use crate::support::{APP_ORIGIN, app, body_json, send};

const OPENAPI: &str = include_str!("../../../../openapi.json");

/// Who may call an operation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Access {
    /// Anyone, signed in or not (spec rule 4.6.2).
    Public,
    /// A signed-in player, admin or not.
    Player,
    /// A player the configuration names an admin.
    Admin,
}

/// Every operation of spec rule 4.6.1, by operation ID. An operation not built yet keeps its place here,
/// so the item that builds it may rename its entry. Two are conditional: list blocked accounts (with rule 4.8.8.4)
/// and unblock (only if rule 4.8.8.5 is built). Only health, sign-in start, sign-in callback and the
/// current season are public (spec rule 4.6.2).
const OPERATIONS: [(&str, Access); 19] = [
    ("start_sign_in", Access::Public),
    ("sign_in_callback", Access::Public),
    ("sign_out", Access::Player),
    ("who_am_i", Access::Player),
    ("set_display_name", Access::Player),
    ("delete_my_account", Access::Player),
    ("get_current_season", Access::Public),
    ("get_my_ballot", Access::Player),
    ("set_or_clear_pick", Access::Player),
    ("get_leaderboard", Access::Player),
    ("get_should_win_statistics", Access::Player),
    ("get_results", Access::Admin),
    ("set_or_clear_winners", Access::Admin),
    ("list_players", Access::Admin),
    ("remove_player", Access::Admin),
    ("list_blocked_accounts", Access::Admin),
    ("unblock_account", Access::Admin),
    ("liveness", Access::Public),
    ("readiness", Access::Public),
];

/// One operation of the document.
struct Operation {
    id: String,
    method: Method,
    path: String,
    /// The response statuses the operation declares, such as `"401"`.
    statuses: Vec<String>,
    access: Access,
}

impl Operation {
    fn is_mutation(&self) -> bool {
        !self.method.is_safe()
    }

    /// The request a page of the app would send, with no cookie: a mutation carries `{}`, which every
    /// mutation's guards accept, so the session is the first thing that can refuse it.
    fn request_from(&self, origin: &str, content_type: &str) -> Request<Body> {
        let request = Request::builder().method(self.method.clone()).uri(self.concrete_path());
        if self.is_mutation() {
            request
                .header(ORIGIN, origin)
                .header(CONTENT_TYPE, content_type)
                .body(Body::from("{}"))
                .unwrap()
        } else {
            request.body(Body::empty()).unwrap()
        }
    }

    /// The path with each parameter, such as `{player_id}`, given the value `1`, so the request reaches the operation.
    fn concrete_path(&self) -> String {
        let mut path = String::new();
        let mut rest = self.path.as_str();
        while let Some(start) = rest.find('{') {
            let end = rest[start..].find('}').expect("a parameter closes") + start;
            path.push_str(&rest[..start]);
            path.push('1');
            rest = &rest[end + 1..];
        }
        path + rest
    }

    fn assert_declares(&self, status: StatusCode) {
        assert!(
            self.statuses.contains(&status.as_u16().to_string()),
            "`{}` answers {status} but does not declare it",
            self.id
        );
    }
}

fn document() -> Value {
    serde_json::from_str(OPENAPI).unwrap()
}

/// Every operation in the document. Fails on one that rule 4.6.1 does not list.
fn operations(document: &Value) -> Vec<Operation> {
    let mut operations = Vec::new();
    for (path, methods) in document["paths"].as_object().unwrap() {
        for (method, operation) in methods.as_object().unwrap() {
            let id = operation["operationId"].as_str().unwrap().to_owned();
            let access = OPERATIONS
                .iter()
                .find(|(listed, _)| *listed == id)
                .unwrap_or_else(|| panic!("`{id}` is not an operation of spec rule 4.6.1"))
                .1;
            operations.push(Operation {
                id,
                method: method.to_uppercase().parse().unwrap(),
                path: path.clone(),
                statuses: operation["responses"].as_object().unwrap().keys().cloned().collect(),
                access,
            });
        }
    }
    operations
}

/// The walk of rule 3.3.2 skips exactly the operations this rule lists as public.
#[test]
fn rule_4_6_2_only_health_sign_in_and_the_current_season_are_public() {
    let mut public: Vec<&str> = OPERATIONS
        .iter()
        .filter(|(_, access)| *access == Access::Public)
        .map(|(id, _)| *id)
        .collect();
    public.sort_unstable();

    assert_eq!(
        public,
        [
            "get_current_season",
            "liveness",
            "readiness",
            "sign_in_callback",
            "start_sign_in"
        ]
    );
}

/// Spec rule 4.6.1 holds "exactly" these operations; plan item P10.4 proves "exactly", once all exist.
#[test]
fn rule_4_6_1_no_operation_falls_outside_the_list() {
    let operations = operations(&document());

    assert!(operations.iter().any(|operation| operation.id == "sign_out"));
}

#[test]
fn rule_6_4_1_every_4xx_and_5xx_response_references_the_shared_shape() {
    let document = document();

    for (path, methods) in document["paths"].as_object().unwrap() {
        for (method, operation) in methods.as_object().unwrap() {
            for (status, response) in operation["responses"].as_object().unwrap() {
                // A redirect, such as sign-in's 303, is no error (spec rule 6.4.1, amended before P3.4).
                if !(status.starts_with('4') || status.starts_with('5')) {
                    continue;
                }
                assert_eq!(
                    response["content"]["application/json"]["schema"]["$ref"], "#/components/schemas/ApiError",
                    "{method} {path} answers {status}"
                );
            }
        }
    }
}

#[sqlx::test]
async fn rule_3_3_2_every_route_outside_the_public_list_refuses_a_request_without_a_session(database: PgPool) {
    let app = app(database);
    let guarded: Vec<Operation> = operations(&document())
        .into_iter()
        .filter(|operation| operation.access != Access::Public)
        .collect();
    assert!(!guarded.is_empty());

    for operation in &guarded {
        let response = send(&app, operation.request_from(APP_ORIGIN, "application/json")).await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "`{}`", operation.id);
        assert_eq!(body_json(response).await["code"], "not_signed_in", "`{}`", operation.id);
        operation.assert_declares(StatusCode::UNAUTHORIZED);
    }
}

#[sqlx::test]
async fn rule_3_2_6_every_mutation_refuses_a_form_post_and_a_foreign_origin_post(database: PgPool) {
    let app = app(database);
    let mutations: Vec<Operation> = operations(&document())
        .into_iter()
        .filter(Operation::is_mutation)
        .collect();
    assert!(!mutations.is_empty());

    for operation in &mutations {
        let form_post = operation.request_from(APP_ORIGIN, "application/x-www-form-urlencoded");
        let foreign_post = operation.request_from("https://elsewhere.example", "application/json");

        let form_answer = send(&app, form_post).await;
        let foreign_answer = send(&app, foreign_post).await;

        assert_eq!(
            form_answer.status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "`{}`",
            operation.id
        );
        assert_eq!(foreign_answer.status(), StatusCode::FORBIDDEN, "`{}`", operation.id);
        operation.assert_declares(StatusCode::UNSUPPORTED_MEDIA_TYPE);
        operation.assert_declares(StatusCode::FORBIDDEN);
    }
}

/// Spec rule 3.3.3: every admin operation, called with a player's session, is refused as `admin_only`.
/// The mutations carry the app's origin and a JSON body, so only the actor can refuse them.
#[cfg(feature = "fake-identity")]
#[sqlx::test]
async fn rule_3_3_3_every_admin_operation_refuses_a_player(database: PgPool) {
    let app = app(database);
    let player = crate::fake_sign_in::signed_in_cookie(&app).await;
    let admin_operations: Vec<Operation> = operations(&document())
        .into_iter()
        .filter(|operation| operation.access == Access::Admin)
        .collect();
    assert!(!admin_operations.is_empty());

    for operation in &admin_operations {
        let mut request = operation.request_from(APP_ORIGIN, "application/json");
        request
            .headers_mut()
            .insert(axum::http::header::COOKIE, player.parse().unwrap());
        let response = send(&app, request).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "`{}`", operation.id);
        assert_eq!(body_json(response).await["code"], "admin_only", "`{}`", operation.id);
        operation.assert_declares(StatusCode::FORBIDDEN);
    }
}
