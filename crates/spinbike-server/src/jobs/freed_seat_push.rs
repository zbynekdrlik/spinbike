//! Staff push when a CUSTOMER frees a spinning seat (#391, owner ROZHODNUTÉ
//! 2026-11-28, variant C — the push half; the Desk block is
//! `routes::freed_seats`).
//!
//! Fired by the cancelling route through [`spawn_notify`] right after the
//! cancel committed — a spawned task, so a slow or failing push service never
//! delays or fails the customer's cancel. Each booking is re-read through
//! `db::freed_seats::get` (only a customer-freed seat qualifies) and pushed to
//! every live staff/admin subscription, but only for a class that has not
//! started and starts within [`PUSH_HORIZON_DAYS`] (a seat freed weeks ahead
//! is not urgent; the Desk block lists it anyway). No anti-spam ledger: one
//! push per cancel event, the event itself is the throttle (like
//! `jobs::pass_renewal`). The click opens `/staff/spinning` on that class.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use sqlx::SqlitePool;

use crate::AppState;
use crate::db;
use crate::db::freed_seats::FreedSeat;
use crate::push::PushHandle;
use anyhow::Result;

/// Push only for a class starting within this many days of the cancel.
pub const PUSH_HORIZON_DAYS: i64 = 8;

/// The push title.
pub const TITLE: &str = "Uvolnilo sa miesto";

/// Slovak short weekday names, Monday first (same as the UI's day labels).
const SK_DAYS: [&str; 7] = ["Po", "Ut", "St", "\u{160}t", "Pi", "So", "Ne"];

/// Spawn the staff push for `booking_ids` (seats the customer just freed).
/// Never blocks and never fails the caller; the outcome is logged.
pub fn spawn_notify(state: &AppState, booking_ids: Vec<i64>) {
    let pool = state.pool.clone();
    let push = state.push.clone();
    tokio::spawn(async move {
        let now = crate::util::now_bratislava();
        match notify(&pool, &push, &booking_ids, now).await {
            Ok(()) => tracing::info!(?booking_ids, "freed-seat push: done"),
            Err(e) => tracing::error!(?booking_ids, error = ?e, "freed-seat push failed"),
        }
    });
}

/// Push every qualifying booking of `booking_ids` to staff (each staff
/// device's outcome is logged; failed sends follow the shared prune policy).
pub async fn notify(
    pool: &SqlitePool,
    push: &PushHandle,
    booking_ids: &[i64],
    now: NaiveDateTime,
) -> Result<()> {
    for &booking_id in booking_ids {
        let Some(seat) = db::freed_seats::get(pool, booking_id).await? else {
            tracing::info!(
                booking_id,
                "freed-seat push skipped: not a customer-freed seat"
            );
            continue;
        };
        if !within_push_horizon(&seat, now) {
            tracing::info!(
                booking_id,
                date = %seat.date,
                start_time = %seat.start_time,
                %now,
                "freed-seat push skipped: class started or more than {PUSH_HORIZON_DAYS} days ahead"
            );
            continue;
        }
        let subs = db::push::list_staff_subscriptions(pool).await?;
        if subs.is_empty() {
            tracing::info!(
                booking_id,
                "freed-seat push skipped: no staff push subscription"
            );
            continue;
        }
        let body = render_body(&seat);
        let url = occurrence_url(seat.template_id, &seat.date);
        // Send per staff user so the shared prune policy logs the right owner.
        let mut by_user: std::collections::BTreeMap<i64, Vec<_>> =
            std::collections::BTreeMap::new();
        for sub in subs {
            by_user.entry(sub.user_id).or_default().push(sub);
        }
        for (user_id, group) in by_user {
            let sent = crate::jobs::notifications::send_to_subscriptions(
                pool,
                push,
                user_id,
                group,
                TITLE,
                &body,
                Some(&url),
            )
            .await?;
            tracing::info!(booking_id, staff_user_id = user_id, sent, %body, "freed-seat push: staff user");
        }
    }
    Ok(())
}

/// Whether the class has not started yet at `now` and starts within
/// [`PUSH_HORIZON_DAYS`].
fn within_push_horizon(seat: &FreedSeat, now: NaiveDateTime) -> bool {
    let Ok(date) = NaiveDate::parse_from_str(&seat.date, "%Y-%m-%d") else {
        return false;
    };
    let Some(start) = crate::booking_rules::class_start(date, &seat.start_time) else {
        return false;
    };
    !crate::booking_rules::has_started(date, &seat.start_time, now)
        && start - now <= Duration::days(PUSH_HORIZON_DAYS)
}

/// `/staff/spinning?t=<template>&d=<date>` — the page reads it through the
/// router at mount (`.claude/rules/router-query-links.md`).
pub fn occurrence_url(template_id: i64, date: &str) -> String {
    format!("/staff/spinning?t={template_id}&d={date}")
}

/// "St 2.12. 18:00 — Jana Novakova sa odhlasil(a), volne 2/19" (+ the guests
/// released with the host).
pub fn render_body(seat: &FreedSeat) -> String {
    let when = match NaiveDate::parse_from_str(&seat.date, "%Y-%m-%d") {
        Ok(d) => format!(
            "{} {}.{}. {}",
            SK_DAYS[d.weekday().num_days_from_monday() as usize],
            d.day(),
            d.month(),
            seat.start_time
        ),
        Err(_) => format!("{} {}", seat.date, seat.start_time),
    };
    let name = display_name(seat);
    let guests = match seat.guests {
        0 => String::new(),
        1 => " (+1 host)".to_string(),
        n => format!(" (+{n} hostia)"),
    };
    let free = (seat.capacity - seat.booked).max(0);
    format!(
        "{when} \u{2014} {name}{guests} sa odhlasil(a), volne {free}/{}",
        seat.capacity
    )
}

/// The customer's name as the Desk shows it (`dashboard/helpers.rs`
/// `user_display_name`): the trimmed name unless empty or the legacy
/// "(no name)", then the company, then the card code, then "Zakaznik".
fn display_name(seat: &FreedSeat) -> &str {
    let name = seat.name.trim();
    if !name.is_empty() && name != "(no name)" {
        return name;
    }
    [seat.company.as_deref(), seat.card_code.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("Zakaznik")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::booking_cancel::{CancelKind, cancel_booking};
    use crate::db::classes::{create_booking, create_template};
    use crate::db::{create_memory_pool, run_migrations};

    fn seat(date: &str, start: &str, guests: i64, booked: i64, capacity: i64) -> FreedSeat {
        FreedSeat {
            booking_id: 1,
            template_id: 4,
            date: date.into(),
            start_time: start.into(),
            user_id: 9,
            name: "Jana Novakova".into(),
            company: None,
            card_code: None,
            guests,
            cancelled_at: "2026-11-30 10:00:00".into(),
            booked,
            capacity,
        }
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn body_names_the_class_the_customer_and_free_seats() {
        assert_eq!(
            render_body(&seat("2026-12-02", "18:00", 0, 18, 19)),
            "St 2.12. 18:00 \u{2014} Jana Novakova sa odhlasil(a), volne 1/19"
        );
        assert_eq!(
            render_body(&seat("2026-12-03", "18:30", 1, 15, 19)),
            "\u{160}t 3.12. 18:30 \u{2014} Jana Novakova (+1 host) sa odhlasil(a), volne 4/19"
        );
        assert_eq!(
            render_body(&seat("2026-12-07", "07:00", 3, 19, 19)),
            "Po 7.12. 07:00 \u{2014} Jana Novakova (+3 hostia) sa odhlasil(a), volne 0/19"
        );
    }

    #[test]
    fn body_falls_back_like_the_desk_when_there_is_no_name() {
        let mut s = seat("2026-12-02", "18:00", 0, 18, 19);
        s.name = "(no name)".into();
        s.company = Some("Firma s.r.o.".into());
        s.card_code = Some("1234567".into());
        assert_eq!(
            render_body(&s),
            "St 2.12. 18:00 \u{2014} Firma s.r.o. sa odhlasil(a), volne 1/19"
        );
        s.company = None;
        assert_eq!(
            render_body(&s),
            "St 2.12. 18:00 \u{2014} 1234567 sa odhlasil(a), volne 1/19"
        );
        s.name = "  ".into();
        s.card_code = Some(" ".into());
        assert_eq!(
            render_body(&s),
            "St 2.12. 18:00 \u{2014} Zakaznik sa odhlasil(a), volne 1/19"
        );
    }

    #[test]
    fn horizon_is_eight_days_and_excludes_started_classes() {
        let s = seat("2026-12-10", "18:00", 0, 0, 19);
        assert!(
            within_push_horizon(&s, at("2026-12-02 18:00:00")),
            "exactly 8 days"
        );
        assert!(
            !within_push_horizon(&s, at("2026-12-02 17:59:59")),
            "8 days + 1 s"
        );
        assert!(within_push_horizon(&s, at("2026-12-10 17:59:59")));
        assert!(
            !within_push_horizon(&s, at("2026-12-10 18:00:00")),
            "started"
        );
    }

    #[test]
    fn url_opens_the_staff_screen_on_that_class() {
        assert_eq!(
            occurrence_url(4, "2026-12-02"),
            "/staff/spinning?t=4&d=2026-12-02"
        );
    }

    async fn setup() -> (SqlitePool, i64, i64, i64) {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let tid = create_template(&pool, 2, "18:00", 60, None, 19)
            .await
            .unwrap();
        let c: i64 =
            sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('c@x', 'C') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();
        let staff: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('s@x', 'S', 'admin') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        (pool, tid, c, staff)
    }

    /// A send attempt is observable without a real push service: the
    /// disabled test handle fails every send, which bumps the subscription's
    /// `failure_count`. So `failure_count` = "a push was attempted to it".
    async fn attempts(pool: &SqlitePool, endpoint: &str) -> i64 {
        sqlx::query_scalar("SELECT failure_count FROM push_subscriptions WHERE endpoint = ?")
            .bind(endpoint)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn pushes_staff_only_for_a_customer_freed_seat() {
        let (pool, tid, c, staff) = setup().await;
        db::push::upsert_subscription(&pool, staff, "https://push.example/staff", "p", "a")
            .await
            .unwrap();
        db::push::upsert_subscription(&pool, c, "https://push.example/customer", "p", "a")
            .await
            .unwrap();
        let mine = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, mine, Some(c), CancelKind::Customer)
            .await
            .unwrap();
        let theirs = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, theirs, Some(staff), CancelKind::Staff)
            .await
            .unwrap();
        let push = PushHandle::from_base64_private_key(""); // disabled: every send fails
        let now = at("2026-11-30 10:00:00");

        notify(&pool, &push, &[theirs], now).await.unwrap();
        assert_eq!(
            attempts(&pool, "https://push.example/staff").await,
            0,
            "staff cancel: no push"
        );

        notify(&pool, &push, &[mine], now).await.unwrap();
        assert_eq!(
            attempts(&pool, "https://push.example/staff").await,
            1,
            "staff device pushed"
        );
        assert_eq!(
            attempts(&pool, "https://push.example/customer").await,
            0,
            "a customer never gets the staff alert"
        );

        // Far ahead: no push (the Desk block still lists it).
        let later = create_booking(&pool, tid, "2026-12-23", c, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, later, Some(c), CancelKind::Customer)
            .await
            .unwrap();
        notify(&pool, &push, &[later], now).await.unwrap();
        assert_eq!(attempts(&pool, "https://push.example/staff").await, 1);
    }

    #[tokio::test]
    async fn blocked_or_deleted_staff_get_no_push() {
        let (pool, _, _, staff) = setup().await;
        db::push::upsert_subscription(&pool, staff, "https://push.example/staff", "p", "a")
            .await
            .unwrap();
        sqlx::query("UPDATE users SET blocked = 1 WHERE id = ?")
            .bind(staff)
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            db::push::list_staff_subscriptions(&pool)
                .await
                .unwrap()
                .is_empty()
        );
        sqlx::query("UPDATE users SET blocked = 0, deleted_at = datetime('now') WHERE id = ?")
            .bind(staff)
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            db::push::list_staff_subscriptions(&pool)
                .await
                .unwrap()
                .is_empty()
        );
    }
}
