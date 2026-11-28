//! Staff endpoints for the Desk's "Odhlasili sa zo spinningu" block (#391,
//! owner ROZHODNUTÉ 2026-11-28, variant C). The rule for what counts as a
//! customer-freed seat lives in `db::freed_seats`; the push half is
//! `jobs::freed_seat_push`.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use spinbike_core::errors::ErrorCode;

use crate::AppState;
use crate::auth::StaffUser;
use crate::db::freed_seats::{self, FreedSeat};
use crate::error::ApiError;
use crate::routes::internal_error;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/staff/freed-seats", get(list))
        .route("/api/staff/freed-seats/{booking_id}/seen", post(seen))
}

/// `GET /api/staff/freed-seats` — every customer-freed booking not yet
/// acked, for a class that has not started (gym-local now), soonest first,
/// with the class's CURRENT `booked`/`capacity`.
async fn list(
    State(state): State<AppState>,
    StaffUser(staff): StaffUser,
) -> Result<Json<Vec<FreedSeat>>, ApiError> {
    let now = crate::util::now_bratislava();
    let rows = freed_seats::list_unseen(&state.pool, now)
        .await
        .map_err(internal_error)?;
    tracing::debug!(staff_id = staff.sub, count = rows.len(), %now, "freed seats listed");
    Ok(Json(rows))
}

/// `POST /api/staff/freed-seats/{booking_id}/seen` — staff "Videne".
/// Idempotent (204 again for an already-acked one); 404
/// `freed_seat_not_found` when the booking is not a customer-freed seat.
async fn seen(
    State(state): State<AppState>,
    StaffUser(staff): StaffUser,
    Path(booking_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !freed_seats::ack(&state.pool, booking_id, staff.sub)
        .await
        .map_err(internal_error)?
    {
        tracing::info!(
            booking_id,
            staff_id = staff.sub,
            "freed seat ack rejected: not a customer-freed seat"
        );
        return Err(ApiError::NotFound(ErrorCode::FreedSeatNotFound));
    }
    tracing::info!(
        booking_id,
        staff_id = staff.sub,
        "freed seat acked (Videne)"
    );
    Ok(StatusCode::NO_CONTENT)
}
