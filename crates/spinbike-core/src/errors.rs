//! Machine-readable, stable error codes for the HTTP API surface.
//!
//! Every API error body carries a snake_case `error_code` (this enum)
//! alongside a human `error` message:
//!
//! ```json
//! { "error_code": "staff_required", "error": "Staff access required" }
//! ```
//!
//! `error_code` is the STABLE contract the UI branches on to localize error
//! banners (#145); `error` is server-authored English and may change without
//! breaking clients that key off the code. The enum lives in `spinbike-core`
//! (not the server crate) so the Leptos UI can deserialize `error_code` into
//! this same type and `match` on it.

use serde::{Deserialize, Serialize};

/// Stable, machine-readable API error code. Serializes as a snake_case string
/// (that string IS the wire contract — do not reorder or rename a variant
/// without updating the UI that matches on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    // --- 401 Unauthorized ---
    InvalidCredentials,
    OauthAccount,
    InvalidOrExpiredLink,
    /// The submitted 6-digit login code is wrong, expired, already used, or
    /// exhausted (#227). Uniform across all those causes — never leaks which.
    InvalidOrExpiredCode,
    /// A syntactically-valid, unexpired JWT whose `sub` no longer resolves to
    /// a live account: the user row is missing (hard-deleted), soft-deleted
    /// (`deleted_at` set), or blocked (#268). The permanent-customer-session
    /// design means the JWT itself can't be revoked, so security-sensitive
    /// authenticated handlers re-check the DB and surface this — 401, not
    /// 404, because the *session* is invalid, not a *resource* missing.
    /// Mirrors the `deleted_at.is_some() || blocked` gate `token_login`
    /// already applies before issuing a session.
    SessionInvalid,
    /// The password-login call (`POST /api/auth/login`) itself, for a
    /// blocked OR soft-deleted account submitting the CORRECT password
    /// (#276). Distinct from `InvalidCredentials` on purpose — this endpoint
    /// already leaks account existence via `OauthAccount` before password
    /// verification, so a dedicated code here adds no NEW enumeration
    /// surface, and it is only returned AFTER a correct password proves the
    /// caller genuinely holds the account. No token is minted. Fixes the
    /// bounce loop `SessionInvalid` (above) would otherwise cause one HTTP
    /// round-trip later: 200 + token -> `/my/balance` 401 -> wipe -> repeat.
    AccountBlocked,
    // --- 403 Forbidden ---
    StaffRequired,
    AdminRequired,
    CardCodeStaffOnly,
    AllowSelfEntryAdminOnly,
    PasswordAdminOnly,
    BookingNotOwned,
    UserBlocked,
    // --- 404 Not Found ---
    UserNotFound,
    TransactionNotFound,
    TransactionAlreadyVoided,
    ServiceNotFound,
    BookingNotFound,
    /// `DELETE /api/admin/instructors/{id}` for an id that does not exist (#381).
    InstructorNotFound,
    /// `POST /api/staff/freed-seats/{booking_id}/seen` for a booking that is
    /// not a seat the customer freed (#391) — missing, active, or cancelled
    /// by staff.
    FreedSeatNotFound,
    // --- 409 Conflict ---
    EmailConflict,
    CardCodeConflict,
    EmailOrCardConflict,
    ClassFull,
    ClassCancelled,
    /// The customer already holds an ACTIVE booking for this exact class
    /// occurrence (`template_id` + `date`) — the partial unique index
    /// `idx_bookings_active` rejected a second one (#378; was a 500).
    AlreadyBooked,
    /// `DELETE /api/admin/instructors/{id}` refused: the instructor still
    /// teaches at least one ACTIVE class template (#381). Reassign or
    /// deactivate the template first.
    InstructorInUse,
    /// A CUSTOMER tried to cancel their own spinning booking after the class
    /// day's 09:00 binding cutoff (#382 R2) — the booking is binding and is
    /// (or is about to be) charged. Staff/admin may still cancel it (with a
    /// refund), the customer may not.
    CancelDeadlinePassed,
    /// `POST /api/bookings` for a class occurrence that already started — a
    /// past date, or today after the start time (#382 R4).
    ClassAlreadyStarted,
    /// A CUSTOMER tried to change the guest count of their booking after the
    /// class day's 09:00 binding cutoff (#389 — same deadline as a cancel,
    /// `booking_rules::customer_may_cancel`). Staff may still change it.
    GuestsDeadlinePassed,
    NoteOnVoidedTransaction,
    DateOnVoidedTransaction,
    /// `patch_valid_until` (`routes/transactions.rs`) rejecting an edit of
    /// `valid_until` on an already-voided (soft-deleted) pass transaction —
    /// the same voided guard `patch_note`/`patch_created_at` already have
    /// (#324, sibling of `NoteOnVoidedTransaction`/`DateOnVoidedTransaction`
    /// above; `patch_valid_until` was the only one of the 4 mutation
    /// endpoints missing it).
    ValidUntilOnVoidedTransaction,
    NoActiveMonthlyPass,
    MonthlyPassExists,
    /// Enabling `auto_renew_pass` requires the customer to hold a pass that is
    /// either currently valid or expired within the contiguity tolerance (≤ 3
    /// days). A bigger gap means a manual desk sale first (#376).
    AutoRenewNeedsActivePass,
    UserAlreadyDeleted,
    /// Staff logged a visit for a user who already has a same-day
    /// visit/entry — from EITHER source: a prior manual log-visit, or a
    /// door self-entry (#234). Warn-then-confirm, not a hard block: the 409
    /// body additionally carries `last_entry_at` (raw UTC `created_at` of
    /// the existing entry) and `source` (`"door"` | `"manual"`) via
    /// `ApiError::conflict_extra`. Resubmit `log-visit` with `force: true`
    /// to log the visit anyway.
    AlreadyVisitedToday,
    /// The submitted email is held by a SOFT-DELETED account (#143). Unlike
    /// `EmailConflict` (a live collision) this is RESOLVABLE by the staff UI:
    /// restore the old account, or free its email. The body carries the
    /// archived account's identity (`conflict_id` / `conflict_name` /
    /// `conflict_deleted_at`).
    EmailBelongsToDeletedAccount,
    // --- 400 Bad Request (the human message carries the specifics) ---
    /// `GET /api/classes` asked for more than 62 days at once (#385). The
    /// staff 8-week grid asks for 56; the cap keeps a typo'd or hostile
    /// range from making the per-day occurrence loop run for years.
    RangeTooLong,
    /// `PUT /api/bookings/{id}/guests` outside 0..=`booking::MAX_GUESTS` (#389).
    TooManyGuests,
    BadRequest,
    // --- 429 Too Many Requests ---
    /// Rate limit hit on a public auth endpoint — e.g. too many login-code
    /// verify attempts (#227). Slow down and retry later.
    TooManyRequests,
    // --- 503 Service Unavailable ---
    MailNotConfigured,
    // --- 500 Internal ---
    Internal,
}

impl ErrorCode {
    /// The canonical, server-authored English message for this code — the
    /// single place each error string lives. Used as the `error` body field
    /// for permission / not-found / conflict / unauthorized codes whose
    /// message is fixed. Dynamic errors (`BadRequest`, and conflicts built
    /// with an explicit message such as a full-class notice) carry their own
    /// message and ignore this default.
    pub const fn message(self) -> &'static str {
        match self {
            ErrorCode::InvalidCredentials => "Invalid email or password",
            ErrorCode::OauthAccount => "Account uses OAuth login",
            ErrorCode::InvalidOrExpiredLink => "Invalid or expired link",
            ErrorCode::InvalidOrExpiredCode => "Invalid or expired code",
            ErrorCode::SessionInvalid => "Session no longer valid, please log in again",
            ErrorCode::AccountBlocked => "Account is blocked",
            ErrorCode::StaffRequired => "Staff access required",
            ErrorCode::AdminRequired => "Admin access required",
            ErrorCode::CardCodeStaffOnly => "Only staff can modify card_code",
            ErrorCode::AllowSelfEntryAdminOnly => "Only admin can modify allow_self_entry",
            ErrorCode::PasswordAdminOnly => "Only admin can set another user's password",
            ErrorCode::BookingNotOwned => "Cannot cancel another user's booking",
            ErrorCode::UserBlocked => "User is blocked",
            ErrorCode::UserNotFound => "User not found",
            ErrorCode::TransactionNotFound => "Transaction not found",
            ErrorCode::TransactionAlreadyVoided => "Transaction already voided",
            ErrorCode::ServiceNotFound => "Service not found",
            ErrorCode::BookingNotFound => "Booking not found",
            ErrorCode::InstructorNotFound => "Instructor not found",
            ErrorCode::FreedSeatNotFound => "Freed seat not found",
            ErrorCode::EmailConflict => "A user with this email already exists",
            ErrorCode::CardCodeConflict => "A user with this card code already exists",
            ErrorCode::EmailOrCardConflict => "A user with this email or card code already exists",
            ErrorCode::ClassFull => "Class is full",
            ErrorCode::ClassCancelled => "Class is cancelled",
            ErrorCode::AlreadyBooked => "User is already booked into this class",
            ErrorCode::InstructorInUse => "Instructor still teaches an active class",
            ErrorCode::CancelDeadlinePassed => "Odhlasit sa da len do 9:00 v den spinningu",
            ErrorCode::ClassAlreadyStarted => "Na hodinu, ktora uz zacala, sa uz neda prihlasit",
            ErrorCode::GuestsDeadlinePassed => "Hosti sa daju menit len do 9:00 v den spinningu",
            ErrorCode::NoteOnVoidedTransaction => "Cannot edit note on a voided transaction",
            ErrorCode::DateOnVoidedTransaction => "Cannot edit date on a voided transaction",
            ErrorCode::ValidUntilOnVoidedTransaction => {
                "Cannot edit valid_until on a voided transaction"
            }
            ErrorCode::NoActiveMonthlyPass => {
                "User has no active monthly pass; use /api/payments/charge"
            }
            ErrorCode::MonthlyPassExists => "a monthly_pass service already exists",
            ErrorCode::AutoRenewNeedsActivePass => {
                "Auto-obnovu mozno zapnut len zakaznikovi s platnou permanentkou — najprv ju predaj"
            }
            ErrorCode::UserAlreadyDeleted => "User already deleted",
            ErrorCode::AlreadyVisitedToday => {
                "User already has a recorded visit/entry today; pass force=true to log anyway"
            }
            ErrorCode::EmailBelongsToDeletedAccount => "This email belongs to a deleted account",
            ErrorCode::RangeTooLong => "Date range too long (max 62 days)",
            ErrorCode::TooManyGuests => "Najviac 4 hostia na jednu rezervaciu",
            ErrorCode::BadRequest => "Bad request",
            ErrorCode::TooManyRequests => "Too many attempts, please try again later",
            ErrorCode::MailNotConfigured => "mail_not_configured",
            ErrorCode::Internal => "Internal server error",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant, with the exact snake_case wire string it MUST serialize
    /// to and its canonical message. This table is the contract; a change to
    /// either column is a deliberate wire-format change, not an accident.
    /// Also serves as the mutation-testing kill for `message()` and the serde
    /// rename mapping.
    const ALL: &[(ErrorCode, &str, &str)] = &[
        (
            ErrorCode::InvalidCredentials,
            "invalid_credentials",
            "Invalid email or password",
        ),
        (
            ErrorCode::OauthAccount,
            "oauth_account",
            "Account uses OAuth login",
        ),
        (
            ErrorCode::InvalidOrExpiredLink,
            "invalid_or_expired_link",
            "Invalid or expired link",
        ),
        (
            ErrorCode::InvalidOrExpiredCode,
            "invalid_or_expired_code",
            "Invalid or expired code",
        ),
        (
            ErrorCode::SessionInvalid,
            "session_invalid",
            "Session no longer valid, please log in again",
        ),
        (
            ErrorCode::AccountBlocked,
            "account_blocked",
            "Account is blocked",
        ),
        (
            ErrorCode::StaffRequired,
            "staff_required",
            "Staff access required",
        ),
        (
            ErrorCode::AdminRequired,
            "admin_required",
            "Admin access required",
        ),
        (
            ErrorCode::CardCodeStaffOnly,
            "card_code_staff_only",
            "Only staff can modify card_code",
        ),
        (
            ErrorCode::AllowSelfEntryAdminOnly,
            "allow_self_entry_admin_only",
            "Only admin can modify allow_self_entry",
        ),
        (
            ErrorCode::PasswordAdminOnly,
            "password_admin_only",
            "Only admin can set another user's password",
        ),
        (
            ErrorCode::BookingNotOwned,
            "booking_not_owned",
            "Cannot cancel another user's booking",
        ),
        (ErrorCode::UserBlocked, "user_blocked", "User is blocked"),
        (ErrorCode::UserNotFound, "user_not_found", "User not found"),
        (
            ErrorCode::TransactionNotFound,
            "transaction_not_found",
            "Transaction not found",
        ),
        (
            ErrorCode::TransactionAlreadyVoided,
            "transaction_already_voided",
            "Transaction already voided",
        ),
        (
            ErrorCode::ServiceNotFound,
            "service_not_found",
            "Service not found",
        ),
        (
            ErrorCode::BookingNotFound,
            "booking_not_found",
            "Booking not found",
        ),
        (
            ErrorCode::InstructorNotFound,
            "instructor_not_found",
            "Instructor not found",
        ),
        (
            ErrorCode::FreedSeatNotFound,
            "freed_seat_not_found",
            "Freed seat not found",
        ),
        (
            ErrorCode::EmailConflict,
            "email_conflict",
            "A user with this email already exists",
        ),
        (
            ErrorCode::CardCodeConflict,
            "card_code_conflict",
            "A user with this card code already exists",
        ),
        (
            ErrorCode::EmailOrCardConflict,
            "email_or_card_conflict",
            "A user with this email or card code already exists",
        ),
        (ErrorCode::ClassFull, "class_full", "Class is full"),
        (
            ErrorCode::ClassCancelled,
            "class_cancelled",
            "Class is cancelled",
        ),
        (
            ErrorCode::AlreadyBooked,
            "already_booked",
            "User is already booked into this class",
        ),
        (
            ErrorCode::InstructorInUse,
            "instructor_in_use",
            "Instructor still teaches an active class",
        ),
        (
            ErrorCode::CancelDeadlinePassed,
            "cancel_deadline_passed",
            "Odhlasit sa da len do 9:00 v den spinningu",
        ),
        (
            ErrorCode::ClassAlreadyStarted,
            "class_already_started",
            "Na hodinu, ktora uz zacala, sa uz neda prihlasit",
        ),
        (
            ErrorCode::GuestsDeadlinePassed,
            "guests_deadline_passed",
            "Hosti sa daju menit len do 9:00 v den spinningu",
        ),
        (
            ErrorCode::NoteOnVoidedTransaction,
            "note_on_voided_transaction",
            "Cannot edit note on a voided transaction",
        ),
        (
            ErrorCode::DateOnVoidedTransaction,
            "date_on_voided_transaction",
            "Cannot edit date on a voided transaction",
        ),
        (
            ErrorCode::ValidUntilOnVoidedTransaction,
            "valid_until_on_voided_transaction",
            "Cannot edit valid_until on a voided transaction",
        ),
        (
            ErrorCode::NoActiveMonthlyPass,
            "no_active_monthly_pass",
            "User has no active monthly pass; use /api/payments/charge",
        ),
        (
            ErrorCode::MonthlyPassExists,
            "monthly_pass_exists",
            "a monthly_pass service already exists",
        ),
        (
            ErrorCode::AutoRenewNeedsActivePass,
            "auto_renew_needs_active_pass",
            "Auto-obnovu mozno zapnut len zakaznikovi s platnou permanentkou \u{2014} najprv ju predaj",
        ),
        (
            ErrorCode::UserAlreadyDeleted,
            "user_already_deleted",
            "User already deleted",
        ),
        (
            ErrorCode::AlreadyVisitedToday,
            "already_visited_today",
            "User already has a recorded visit/entry today; pass force=true to log anyway",
        ),
        (
            ErrorCode::EmailBelongsToDeletedAccount,
            "email_belongs_to_deleted_account",
            "This email belongs to a deleted account",
        ),
        (
            ErrorCode::RangeTooLong,
            "range_too_long",
            "Date range too long (max 62 days)",
        ),
        (
            ErrorCode::TooManyGuests,
            "too_many_guests",
            "Najviac 4 hostia na jednu rezervaciu",
        ),
        (ErrorCode::BadRequest, "bad_request", "Bad request"),
        (
            ErrorCode::TooManyRequests,
            "too_many_requests",
            "Too many attempts, please try again later",
        ),
        (
            ErrorCode::MailNotConfigured,
            "mail_not_configured",
            "mail_not_configured",
        ),
        (ErrorCode::Internal, "internal", "Internal server error"),
    ];

    #[test]
    fn code_serializes_to_snake_case_and_roundtrips() {
        for (code, wire, _msg) in ALL {
            let json = serde_json::to_value(code).unwrap();
            assert_eq!(
                json,
                serde_json::Value::String((*wire).to_string()),
                "{code:?}"
            );
            let back: ErrorCode = serde_json::from_value(json).unwrap();
            assert_eq!(back, *code, "roundtrip {code:?}");
        }
    }

    #[test]
    fn message_matches_table() {
        for (code, _wire, msg) in ALL {
            assert_eq!(code.message(), *msg, "message for {code:?}");
        }
    }
}
