//! "Is this customer a spinner?" — drives the "Moje spinningy" card at the
//! top of the customer home (#382 R7, narrowed by #392); everyone else sees
//! no spinning card, only the discreet "Spinning" menu entry.

use crate::db::error::Result;
use sqlx::SqlitePool;

/// Is `user_id` a spinner as of the gym-local `today`? True ONLY when the
/// customer has spinning in the app right now: an ACTIVE recurring slot
/// (`persistent_bookings.ended_at IS NULL`), OR a non-cancelled booking
/// dated `today` or later. Spinning HISTORY — a past booking, a Spinning
/// transaction — never counts (#392, owner directive 2026-11-28, reversing
/// #382 R7's 365-day history rule, which flagged 149 of 559 customers and
/// showed them an EMPTY card: "nemas otravovat informaciami o spiningu
/// ktory nechodia na spining").
pub async fn is_spinner(pool: &SqlitePool, user_id: i64, today: chrono::NaiveDate) -> Result<bool> {
    let spinner: i64 = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persistent_bookings
                         WHERE user_id = ?1 AND ended_at IS NULL)
             OR EXISTS (SELECT 1 FROM bookings
                         WHERE user_id = ?1 AND cancelled_at IS NULL AND date >= ?2)",
    )
    .bind(user_id)
    .bind(today.to_string())
    .fetch_one(pool)
    .await?;
    Ok(spinner != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::booking_cancel::{CancelKind, cancel_booking};
    use crate::db::classes::{create_booking, create_template};
    use crate::db::{create_memory_pool, run_migrations};

    async fn setup() -> SqlitePool {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        pool
    }

    async fn make_user(pool: &SqlitePool, email: &str) -> i64 {
        sqlx::query_scalar("INSERT INTO users (email, name) VALUES (?, 'S') RETURNING id")
            .bind(email)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn visit(pool: &SqlitePool, uid: i64, kind: &str, created_at: &str, voided: bool) {
        sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, created_at, deleted_at)
             VALUES (?, (SELECT id FROM services WHERE kind = ?), 0.0, 'visit', ?,
                     CASE WHEN ? THEN datetime('now') END)",
        )
        .bind(uid)
        .bind(kind)
        .bind(created_at)
        .bind(voided)
        .execute(pool)
        .await
        .unwrap();
    }

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 12).unwrap()
    }

    /// #392 (owner, reverses #382 R7): spinning HISTORY never makes a
    /// spinner — a past Spinning transaction, even yesterday, shows no card.
    #[tokio::test]
    async fn past_spinning_transactions_do_not_make_a_spinner() {
        let pool = setup().await;
        let uid = make_user(&pool, "hist@test.com").await;
        visit(&pool, uid, "group_class", "2026-10-11 10:00:00", false).await;
        visit(&pool, uid, "group_class", "2026-02-12 10:00:00", false).await;
        assert!(
            !is_spinner(&pool, uid, today()).await.unwrap(),
            "past Spinning transactions alone are not spinning in the app"
        );
    }

    /// #392: a past booking does not count; one from today on does.
    #[tokio::test]
    async fn only_bookings_from_today_on_count() {
        let pool = setup().await;
        let tid = create_template(&pool, 4, "18:00", 60, None, 10)
            .await
            .unwrap();
        let past = make_user(&pool, "past@test.com").await;
        create_booking(&pool, tid, "2026-10-11", past, None, "manual")
            .await
            .unwrap();
        assert!(
            !is_spinner(&pool, past, today()).await.unwrap(),
            "yesterday's booking"
        );
        let now = make_user(&pool, "now@test.com").await;
        create_booking(&pool, tid, "2026-10-12", now, None, "manual")
            .await
            .unwrap();
        assert!(
            is_spinner(&pool, now, today()).await.unwrap(),
            "a booking today"
        );
    }

    /// Gym-only visits and voided spinning visits never make a spinner.
    #[tokio::test]
    async fn gym_visits_and_voided_spinning_do_not_count() {
        let pool = setup().await;
        let uid = make_user(&pool, "gym@test.com").await;
        assert!(
            !is_spinner(&pool, uid, today()).await.unwrap(),
            "nothing yet"
        );
        visit(&pool, uid, "single_entry", "2026-10-01 10:00:00", false).await;
        assert!(!is_spinner(&pool, uid, today()).await.unwrap(), "gym only");
        visit(&pool, uid, "group_class", "2026-09-01 10:00:00", true).await;
        assert!(!is_spinner(&pool, uid, today()).await.unwrap(), "voided");
    }

    /// A non-cancelled booking counts, a cancelled one does not; an active
    /// recurring subscription counts on its own.
    #[tokio::test]
    async fn bookings_and_recurring_slots_count() {
        let pool = setup().await;
        let uid = make_user(&pool, "bk@test.com").await;
        let tid = create_template(&pool, 4, "18:00", 60, None, 10)
            .await
            .unwrap();
        let bid = create_booking(&pool, tid, "2026-10-23", uid, None, "manual")
            .await
            .unwrap();
        assert!(is_spinner(&pool, uid, today()).await.unwrap(), "booking");
        cancel_booking(&pool, bid, Some(uid), CancelKind::Customer)
            .await
            .unwrap();
        assert!(!is_spinner(&pool, uid, today()).await.unwrap(), "cancelled");

        let recurring = make_user(&pool, "rc@test.com").await;
        crate::db::persistent_bookings::create(&pool, recurring, tid)
            .await
            .unwrap();
        assert!(
            is_spinner(&pool, recurring, today()).await.unwrap(),
            "recurring"
        );
        sqlx::query("UPDATE persistent_bookings SET ended_at = datetime('now') WHERE user_id = ?")
            .bind(recurring)
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            !is_spinner(&pool, recurring, today()).await.unwrap(),
            "an ended slot does not count"
        );
    }
}
