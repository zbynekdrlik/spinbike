//! Spinning seats the CUSTOMER freed (#391, owner ROZHODNUTÉ 2026-11-28,
//! variant C): the Desk's "Odhlasili sa zo spinningu" block and the staff
//! push both read them from here.
//!
//! **The booking row IS the event** — no separate table. A cancelled booking
//! is *customer-freed* when the customer did it themselves
//! ([`CUSTOMER_FREED_SQL`]): a `customer` cancel, or an `unsubscribe` the
//! customer caused by ending their own recurring slot (stamped
//! `cancelled_by = user_id` by `db::persistent_bookings::set_subscriptions`;
//! a staff-ended slot carries the staff id, a staff cancel is kind `staff`).
//! Staff "Videne" stamps `bookings.freed_seen_at`/`freed_seen_by` (V33), so
//! the ack syncs across the CEO's devices.

use crate::db::booking_guests::SEATS_SQL;
use crate::db::error::Result;
use sqlx::SqlitePool;

/// WHERE fragment (alias `b` = the cancelled booking): the seat was freed by
/// the customer. Excludes staff cancels, staff-ended slots and legacy
/// unsubscribes with no `cancelled_by`.
pub const CUSTOMER_FREED_SQL: &str = "b.cancelled_at IS NOT NULL \
     AND b.cancelled_by = b.user_id \
     AND b.cancel_kind IN ('customer', 'unsubscribe')";

/// One customer-freed booking, with the class's CURRENT occupancy.
#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, PartialEq)]
pub struct FreedSeat {
    pub booking_id: i64,
    pub template_id: i64,
    /// Class date, `YYYY-MM-DD`.
    pub date: String,
    /// Class start, `HH:MM` gym-local.
    pub start_time: String,
    pub user_id: i64,
    pub name: String,
    pub company: Option<String>,
    pub card_code: Option<String>,
    /// Guests released with the host (#389) — seats freed = 1 + guests.
    pub guests: i64,
    /// When the booking was cancelled (UTC, SQLite `datetime('now')`).
    pub cancelled_at: String,
    /// Seats taken on that class NOW (host + guests of active bookings).
    pub booked: i64,
    pub capacity: i64,
}

fn select_sql(extra_where: &str) -> String {
    format!(
        "SELECT b.id AS booking_id, b.template_id, b.date, t.start_time, b.user_id,
                COALESCE(u.name, '') AS name, u.company, u.card_code, b.guests,
                b.cancelled_at,
                (SELECT {SEATS_SQL} FROM bookings a
                  WHERE a.template_id = b.template_id AND a.date = b.date
                    AND a.cancelled_at IS NULL) AS booked,
                t.capacity
           FROM bookings b
           JOIN class_templates t ON t.id = b.template_id
           JOIN users u ON u.id = b.user_id
          WHERE {CUSTOMER_FREED_SQL} {extra_where}"
    )
}

/// The Desk block: every customer-freed booking staff has not acked yet,
/// for a class that has not started at the gym-local `now` (start
/// inclusive, like `booking_rules::has_started`), is not a cancelled
/// occurrence, and that the customer did not book again. Only the customer's
/// NEWEST booking of a class counts, so cancel -> rebook -> cancel shows one
/// row (and one "Videne" clears it). Soonest class first.
pub async fn list_unseen(pool: &SqlitePool, now: chrono::NaiveDateTime) -> Result<Vec<FreedSeat>> {
    let sql = select_sql(
        "AND b.freed_seen_at IS NULL
         AND (b.date || ' ' || t.start_time || ':00') > ?
         AND NOT EXISTS (SELECT 1 FROM class_cancellations c
                          WHERE c.template_id = b.template_id AND c.date = b.date)
         AND NOT EXISTS (SELECT 1 FROM bookings r
                          WHERE r.template_id = b.template_id AND r.date = b.date
                            AND r.user_id = b.user_id AND r.cancelled_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM bookings n
                          WHERE n.template_id = b.template_id AND n.date = b.date
                            AND n.user_id = b.user_id AND n.id > b.id)
         ORDER BY b.date, t.start_time, b.cancelled_at, b.id",
    );
    let rows = sqlx::query_as::<_, FreedSeat>(&sql)
        .bind(now.format("%Y-%m-%d %H:%M:%S").to_string())
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// One booking, when it is customer-freed (any ack state) — the push reads
/// it right after the cancel.
pub async fn get(pool: &SqlitePool, booking_id: i64) -> Result<Option<FreedSeat>> {
    let sql = select_sql("AND b.id = ?");
    let row = sqlx::query_as::<_, FreedSeat>(&sql)
        .bind(booking_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// Staff "Videne": ack a customer-freed booking. Idempotent — a second ack
/// keeps the first time and staff id. `false` when the id is not a
/// customer-freed booking at all.
pub async fn ack(pool: &SqlitePool, booking_id: i64, staff_id: i64) -> Result<bool> {
    let sql = format!(
        "UPDATE bookings AS b
            SET freed_seen_at = COALESCE(b.freed_seen_at, datetime('now')),
                freed_seen_by = COALESCE(b.freed_seen_by, ?)
          WHERE b.id = ? AND {CUSTOMER_FREED_SQL}"
    );
    let n = sqlx::query(&sql)
        .bind(staff_id)
        .bind(booking_id)
        .execute(pool)
        .await?
        .rows_affected();
    Ok(n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::booking_cancel::{CancelKind, cancel_booking};
    use crate::db::classes::{create_booking, create_template};
    use crate::db::{create_memory_pool, run_migrations};
    use chrono::NaiveDateTime;

    async fn setup() -> SqlitePool {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        pool
    }

    async fn user(pool: &SqlitePool, email: &str, role: &str) -> i64 {
        sqlx::query_scalar("INSERT INTO users (email, name, role) VALUES (?, ?, ?) RETURNING id")
            .bind(email)
            .bind(email)
            .bind(role)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    /// A Wed 18:00 class with capacity 3.
    async fn class(pool: &SqlitePool) -> i64 {
        create_template(pool, 2, "18:00", 60, None, 3)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn customer_cancel_is_listed_with_current_seats_and_guests() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let other = user(&pool, "o@x", "customer").await;
        let b = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
            .await
            .unwrap();
        sqlx::query("UPDATE bookings SET guests = 1 WHERE id = ?")
            .bind(b)
            .execute(&pool)
            .await
            .unwrap();
        create_booking(&pool, tid, "2026-12-02", other, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, b, Some(c), CancelKind::Customer)
            .await
            .unwrap();

        let rows = list_unseen(&pool, at("2026-12-01 10:00:00")).await.unwrap();
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(
            (
                r.booking_id,
                r.template_id,
                r.date.as_str(),
                r.start_time.as_str()
            ),
            (b, tid, "2026-12-02", "18:00")
        );
        assert_eq!((r.user_id, r.name.as_str(), r.guests), (c, "c@x", 1));
        assert_eq!(
            (r.booked, r.capacity),
            (1, 3),
            "current seats: only the other customer's booking is active"
        );
        assert_eq!(get(&pool, b).await.unwrap().as_ref(), Some(r));
    }

    #[tokio::test]
    async fn staff_cancel_and_staff_ended_slot_are_not_customer_freed() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let staff = user(&pool, "s@x", "staff").await;
        let b1 = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, b1, Some(staff), CancelKind::Staff)
            .await
            .unwrap();
        // A staff-ended recurring slot (kind unsubscribe, cancelled_by staff).
        crate::db::persistent_bookings::create(&pool, c, tid)
            .await
            .unwrap();
        let b2 = create_booking(&pool, tid, "2026-12-09", c, None, "persistent")
            .await
            .unwrap();
        crate::db::persistent_bookings::end_and_cancel_future(
            &pool,
            c,
            tid,
            at("2026-12-01 10:00:00"),
            Some(staff),
        )
        .await
        .unwrap();

        assert!(
            list_unseen(&pool, at("2026-12-01 10:00:00"))
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(get(&pool, b1).await.unwrap(), None);
        assert_eq!(get(&pool, b2).await.unwrap(), None);
        assert!(!ack(&pool, b1, staff).await.unwrap(), "not ackable");
    }

    #[tokio::test]
    async fn customer_ended_slot_is_customer_freed() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let now = at("2026-12-01 10:00:00");
        crate::db::persistent_bookings::set_subscriptions(&pool, c, &[tid], now)
            .await
            .unwrap();
        let b = create_booking(&pool, tid, "2026-12-02", c, None, "persistent")
            .await
            .unwrap();
        crate::db::persistent_bookings::set_subscriptions(&pool, c, &[], now)
            .await
            .unwrap();
        let rows = list_unseen(&pool, now).await.unwrap();
        assert_eq!(
            rows.iter().map(|r| r.booking_id).collect::<Vec<_>>(),
            vec![b]
        );
    }

    #[tokio::test]
    async fn ack_hides_it_and_is_idempotent() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let s1 = user(&pool, "s1@x", "admin").await;
        let s2 = user(&pool, "s2@x", "staff").await;
        let b = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
            .await
            .unwrap();
        cancel_booking(&pool, b, Some(c), CancelKind::Customer)
            .await
            .unwrap();
        let now = at("2026-12-01 10:00:00");

        assert!(ack(&pool, b, s1).await.unwrap());
        assert!(list_unseen(&pool, now).await.unwrap().is_empty());
        assert!(ack(&pool, b, s2).await.unwrap(), "second ack still OK");
        let by: Option<i64> = sqlx::query_scalar("SELECT freed_seen_by FROM bookings WHERE id = ?")
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(by, Some(s1), "first ack wins");
        assert!(!ack(&pool, 999_999, s1).await.unwrap());
    }

    #[tokio::test]
    async fn hidden_once_the_class_starts_is_cancelled_or_rebooked() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let d = user(&pool, "d@x", "customer").await;
        let e = user(&pool, "e@x", "customer").await;
        let mut ids = Vec::new();
        for (u, date) in [(c, "2026-12-02"), (d, "2026-12-09"), (e, "2026-12-16")] {
            let b = create_booking(&pool, tid, date, u, None, "manual")
                .await
                .unwrap();
            cancel_booking(&pool, b, Some(u), CancelKind::Customer)
                .await
                .unwrap();
            ids.push(b);
        }
        let listed = |now: &'static str| {
            let pool = pool.clone();
            async move {
                list_unseen(&pool, at(now))
                    .await
                    .unwrap()
                    .into_iter()
                    .map(|r| r.booking_id)
                    .collect::<Vec<_>>()
            }
        };
        assert_eq!(listed("2026-12-02 17:59:59").await, ids);
        // Start inclusive: at 18:00:00 the 2.12. class has started.
        assert_eq!(listed("2026-12-02 18:00:00").await, ids[1..].to_vec());

        crate::db::classes::cancel_occurrence(&pool, tid, "2026-12-09", None, None)
            .await
            .unwrap();
        // The customer of 16.12. booked again.
        create_booking(&pool, tid, "2026-12-16", e, None, "manual")
            .await
            .unwrap();
        assert!(listed("2026-12-02 18:00:00").await.is_empty());
    }

    #[tokio::test]
    async fn cancel_rebook_cancel_shows_one_row() {
        let pool = setup().await;
        let tid = class(&pool).await;
        let c = user(&pool, "c@x", "customer").await;
        let staff = user(&pool, "s@x", "staff").await;
        let mut ids = Vec::new();
        for _ in 0..2 {
            let b = create_booking(&pool, tid, "2026-12-02", c, None, "manual")
                .await
                .unwrap();
            cancel_booking(&pool, b, Some(c), CancelKind::Customer)
                .await
                .unwrap();
            ids.push(b);
        }
        let last = ids[1];
        let now = at("2026-12-01 10:00:00");
        let rows = list_unseen(&pool, now).await.unwrap();
        assert_eq!(
            rows.iter().map(|r| r.booking_id).collect::<Vec<_>>(),
            vec![last]
        );
        assert!(ack(&pool, last, staff).await.unwrap());
        assert!(list_unseen(&pool, now).await.unwrap().is_empty());
    }
}
