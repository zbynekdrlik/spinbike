//! #391 — seats the CUSTOMER freed, through the real router: the Desk list
//! `GET /api/staff/freed-seats`, the "Videne" ack, and the staff push fired
//! off the request path. Dates a week ahead, so the verdict never depends on
//! the real time of day.

mod helpers;

use axum::http::StatusCode;
use chrono::{Datelike, Duration, NaiveDate};
use helpers::{TestApp, delete, get, post_json, put_json};
use serde_json::json;
use spinbike_server::db::classes as db_classes;

fn week_ahead() -> NaiveDate {
    spinbike_server::util::today_bratislava() + Duration::days(7)
}

async fn template_on(app: &TestApp, date: NaiveDate) -> i64 {
    let weekday = date.weekday().num_days_from_monday() as i64;
    db_classes::create_template(&app.pool, weekday, "23:50", 60, None, 19)
        .await
        .unwrap()
}

async fn booking(app: &TestApp, tid: i64, date: NaiveDate, source: &str) -> i64 {
    db_classes::create_booking(
        &app.pool,
        tid,
        &date.to_string(),
        app.customer_id,
        None,
        source,
    )
    .await
    .unwrap()
}

async fn list(app: &TestApp) -> serde_json::Value {
    let (status, body) = app
        .request(get("/api/staff/freed-seats", &app.staff_token))
        .await;
    assert_eq!(status, StatusCode::OK, "got {body}");
    body
}

fn seen_uri(bid: i64) -> String {
    format!("/api/staff/freed-seats/{bid}/seen")
}

#[tokio::test]
async fn customer_cancel_shows_on_the_desk_until_staff_acks_it() {
    let app = TestApp::new().await;
    let day = week_ahead();
    let tid = template_on(&app, day).await;
    let bid = booking(&app, tid, day, "manual").await;

    let (status, _) = app
        .request(delete(&format!("/api/bookings/{bid}"), &app.customer_token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let rows = list(&app).await;
    assert_eq!(rows.as_array().unwrap().len(), 1, "got {rows}");
    let r = &rows[0];
    assert_eq!(r["booking_id"], bid);
    assert_eq!(r["template_id"], tid);
    assert_eq!(r["date"], day.to_string());
    assert_eq!(r["start_time"], "23:50");
    assert_eq!(r["user_id"], app.customer_id);
    assert_eq!(r["booked"], 0);
    assert_eq!(r["capacity"], 19);

    let (status, _) = app
        .request(post_json(&seen_uri(bid), &app.staff_token, &json!({})))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(list(&app).await, json!([]), "acked -> hidden");
    // Idempotent.
    let (status, _) = app
        .request(post_json(&seen_uri(bid), &app.admin_token, &json!({})))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn staff_cancel_never_shows_and_cannot_be_acked() {
    let app = TestApp::new().await;
    let day = week_ahead();
    let tid = template_on(&app, day).await;
    let bid = booking(&app, tid, day, "manual").await;
    let (status, _) = app
        .request(delete(&format!("/api/bookings/{bid}"), &app.staff_token))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(list(&app).await, json!([]));

    let (status, body) = app
        .request(post_json(&seen_uri(bid), &app.staff_token, &json!({})))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error_code"], "freed_seat_not_found", "got {body}");
}

#[tokio::test]
async fn customer_ending_a_slot_shows_but_staff_ending_it_does_not() {
    let app = TestApp::new().await;
    let day = week_ahead();
    let tid = template_on(&app, day).await;

    // Staff ends the customer's slot: not customer-freed.
    spinbike_server::db::persistent_bookings::create(&app.pool, app.customer_id, tid)
        .await
        .unwrap();
    let b1 = booking(&app, tid, day, "persistent").await;
    let (status, _) = app
        .request(delete(
            &format!("/api/users/{}/persistent-bookings/{tid}", app.customer_id),
            &app.staff_token,
        ))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(list(&app).await, json!([]), "staff-ended slot");
    let by: Option<i64> = sqlx::query_scalar("SELECT cancelled_by FROM bookings WHERE id = ?")
        .bind(b1)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(by, Some(app.staff_id));

    // The customer ends their own slot: customer-freed.
    let day2 = day + Duration::days(7);
    spinbike_server::db::persistent_bookings::create(&app.pool, app.customer_id, tid)
        .await
        .unwrap();
    let b2 = booking(&app, tid, day2, "persistent").await;
    let (status, body) = app
        .request(put_json(
            "/api/my/persistent-bookings",
            &app.customer_token,
            &json!({"template_ids": []}),
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "got {body}");
    let rows = list(&app).await;
    let ids: Vec<i64> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["booking_id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![b2]);
}

#[tokio::test]
async fn customers_cannot_read_or_ack_the_staff_list() {
    let app = TestApp::new().await;
    let (status, _) = app
        .request(get("/api/staff/freed-seats", &app.customer_token))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = app
        .request(post_json(&seen_uri(1), &app.customer_token, &json!({})))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

async fn push_attempts(app: &TestApp, endpoint: &str) -> i64 {
    sqlx::query_scalar("SELECT failure_count FROM push_subscriptions WHERE endpoint = ?")
        .bind(endpoint)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

/// The push is spawned off the request path. The test app's push handle
/// holds the public test VAPID key, but the seeded subscription's placeholder
/// `p256dh` cannot be encrypted to, so every send fails locally (no network)
/// and bumps the staff subscription's `failure_count` — that counter is the
/// observable "a push was attempted". A staff cancel first, then a customer cancel: exactly
/// one attempt.
#[tokio::test]
async fn only_the_customer_cancel_pushes_staff() {
    let app = TestApp::new().await;
    let endpoint = "https://push.example/staff-device";
    spinbike_server::db::push::upsert_subscription(&app.pool, app.admin_id, endpoint, "p", "a")
        .await
        .unwrap();
    let day = spinbike_server::util::today_bratislava() + Duration::days(2);
    let tid = template_on(&app, day).await;

    let staff_cancelled = booking(&app, tid, day, "manual").await;
    let (status, _) = app
        .request(delete(
            &format!("/api/bookings/{staff_cancelled}"),
            &app.staff_token,
        ))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let customer_cancelled = booking(&app, tid, day, "manual").await;
    let (status, _) = app
        .request(delete(
            &format!("/api/bookings/{customer_cancelled}"),
            &app.customer_token,
        ))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let mut n = 0;
    for _ in 0..100 {
        n = push_attempts(&app, endpoint).await;
        if n > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(n, 1, "the customer cancel pushed");
    // Give a (wrong) staff-cancel push the same chance to land.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(
        push_attempts(&app, endpoint).await,
        1,
        "the staff cancel did not"
    );
}

/// The customer ending their own slot pushes staff too (one cancelled
/// booking within 8 days -> one attempt); a slot PUT that cancels nothing
/// pushes nothing.
#[tokio::test]
async fn a_customer_ending_a_slot_pushes_staff() {
    let app = TestApp::new().await;
    let endpoint = "https://push.example/staff-device-slot";
    spinbike_server::db::push::upsert_subscription(&app.pool, app.admin_id, endpoint, "p", "a")
        .await
        .unwrap();
    let day = spinbike_server::util::today_bratislava() + Duration::days(2);
    let tid = template_on(&app, day).await;

    // Nothing to cancel yet: no push.
    let (status, _) = app
        .request(put_json(
            "/api/my/persistent-bookings",
            &app.customer_token,
            &json!({"template_ids": []}),
        ))
        .await;
    assert_eq!(status, StatusCode::OK);

    spinbike_server::db::persistent_bookings::create(&app.pool, app.customer_id, tid)
        .await
        .unwrap();
    booking(&app, tid, day, "persistent").await;
    let (status, _) = app
        .request(put_json(
            "/api/my/persistent-bookings",
            &app.customer_token,
            &json!({"template_ids": []}),
        ))
        .await;
    assert_eq!(status, StatusCode::OK);

    let mut n = 0;
    for _ in 0..100 {
        n = push_attempts(&app, endpoint).await;
        if n > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(n, 1, "the freed slot booking pushed staff");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(push_attempts(&app, endpoint).await, 1);
}
