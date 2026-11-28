//! "Odhlasili sa zo spinningu" — the Desk block ABOVE the negative-balance
//! list (#391, owner ROZHODNUTÉ 2026-11-28, variant C): one row per seat a
//! CUSTOMER freed (their own cancel or ending their own recurring slot) for a
//! class that has not started yet, with the class's CURRENT free seats, until
//! staff clicks "Videne" (a server-side ack, so it syncs across devices).
//!
//! Source of truth: `GET /api/staff/freed-seats` (the server decides what
//! counts and when a class started — no time-zone math here). Refetches on
//! the parent's `txn_refresh`, after an ack, and every [`POLL_MS`] while
//! mounted so a seat freed while the Desk is open still shows up.

use leptos::logging;
use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::i18n::{self, Lang};
use crate::util::RequestId;

/// Re-poll interval while the Desk idles.
const POLL_MS: u32 = 60_000;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct FreedSeat {
    pub booking_id: i64,
    pub template_id: i64,
    pub date: String,
    pub start_time: String,
    pub user_id: i64,
    pub name: String,
    pub company: Option<String>,
    pub card_code: Option<String>,
    pub guests: i64,
    pub cancelled_at: String,
    pub booked: i64,
    pub capacity: i64,
}

#[component]
pub fn FreedSeatsList(txn_refresh: ReadSignal<u32>, lang: ReadSignal<Lang>) -> impl IntoView {
    let (rows, set_rows) = signal::<Vec<FreedSeat>>(Vec::new());
    let (error, set_error) = signal(String::new());
    let (poll, set_poll) = signal(0u32);

    let req_id = RequestId::new();
    Effect::new(move |_| {
        let _ = txn_refresh.get();
        let _ = poll.get();
        let token = req_id.next();
        spawn_local(async move {
            let result = api::get::<Vec<FreedSeat>>("/api/staff/freed-seats").await;
            if !token.is_latest() {
                return;
            }
            match result {
                Ok(fetched) => set_rows.set(fetched),
                Err(e) => {
                    // Keep the last good rows (a transient failure must not
                    // hide a freed seat), but log why.
                    logging::warn!("freed-seats fetch failed: {e}");
                }
            }
        });
    });

    // Poll while mounted. `try_update` returns None once this component (and
    // its signal) is disposed — the loop then ends on its own.
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(POLL_MS).await;
            if set_poll.try_update(|v| *v = v.wrapping_add(1)).is_none() {
                break;
            }
        }
    });

    let on_seen = move |booking_id: i64| {
        set_error.set(String::new());
        // Read before the await: the Desk may unmount meanwhile (staff opened
        // a card), and a disposed signal must not be read afterwards.
        let error_text = i18n::t(lang.get_untracked(), "freed_seen_error");
        spawn_local(async move {
            let path = format!("/api/staff/freed-seats/{booking_id}/seen");
            match api::post_no_content(&path, &serde_json::json!({})).await {
                Ok(()) => {
                    let _ = set_rows.try_update(|r| r.retain(|s| s.booking_id != booking_id));
                }
                Err(e) => {
                    logging::warn!("freed-seat ack failed booking_id={booking_id}: {e}");
                    // `try_*`: the block may be gone by now — nothing to show.
                    let _ = set_error.try_set(error_text.to_string());
                    let _ = set_poll.try_update(|v| *v = v.wrapping_add(1));
                }
            }
        });
    };

    view! {
        {move || {
            let rows = rows.get();
            if rows.is_empty() {
                return view! { <span></span> }.into_any();
            }
            let l = lang.get();
            let heading = format!("{}  \u{b7}  {}", i18n::t(l, "freed_heading"), rows.len());
            let items = rows.into_iter().map(|r| {
                let id = r.booking_id;
                let href = crate::pages::staff_spinning::model::occurrence_href(r.template_id, &r.date);
                let name = super::helpers::user_display_name(
                    &r.name,
                    r.company.as_deref(),
                    r.card_code.as_deref(),
                );
                let who = format!("{name}{}", guests_suffix(r.guests, l));
                let meta = format!(
                    "{}: {}",
                    i18n::t(l, "freed_cancelled_at"),
                    i18n::fmt_datetime_str(&r.cancelled_at, l)
                );
                let free = free_label(r.booked, r.capacity, l);
                view! {
                    <div class="freed-seat-row" data-testid="freed-seat-row" data-booking-id=id.to_string()>
                        <div class="freed-seat-row__text">
                            <a class="freed-seat-row__class" href=href data-testid="freed-seat-class">
                                {class_label(&r.date, &r.start_time, l)}
                            </a>
                            <span class="freed-seat-row__name" data-testid="freed-seat-name">{who}</span>
                            <span class="freed-seat-row__meta">
                                {meta}
                                " \u{b7} "
                                <span data-testid="freed-seat-free">{free}</span>
                            </span>
                        </div>
                        <button
                            type="button"
                            class="btn btn--outline btn--compact"
                            data-testid="freed-seat-seen"
                            on:click=move |_| on_seen(id)
                        >
                            {i18n::t(l, "freed_seen")}
                        </button>
                    </div>
                }
            }).collect_view();
            view! {
                <div class="card mb-2 freed-seats-list" data-testid="freed-seats-list">
                    <div class="card__body">
                        <h3 class="freed-seats-list__heading">{heading}</h3>
                        {move || {
                            let e = error.get();
                            (!e.is_empty()).then(|| view! {
                                <div class="alert alert-error" data-testid="freed-seat-error">{e}</div>
                            })
                        }}
                        {items}
                    </div>
                </div>
            }.into_any()
        }}
    }
}

/// "St 02.12. 18:00" — the class occurrence (date + start, gym-local).
fn class_label(date: &str, start_time: &str, lang: Lang) -> String {
    match chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        Ok(d) => format!(
            "{} {} {start_time}",
            i18n::fmt_weekday_short(d, lang),
            i18n::fmt_date_short(d, lang)
        ),
        Err(_) => format!("{date} {start_time}"),
    }
}

/// "volne 3/19" — free seats NOW.
fn free_label(booked: i64, capacity: i64, lang: Lang) -> String {
    let free = (capacity - booked).max(0);
    format!("{} {free}/{capacity}", i18n::t(lang, "freed_free"))
}

/// " (+1 host)" / " (+2 hostia)" — guests released with the host (#389).
fn guests_suffix(guests: i64, lang: Lang) -> String {
    match guests {
        n if n <= 0 => String::new(),
        1 => format!(" (+1 {})", i18n::t(lang, "freed_guest_one")),
        n => format!(" (+{n} {})", i18n::t(lang, "freed_guest_many")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    // No wasm_bindgen_test_configure! — CI uses wasm-pack test --node (not browser).

    #[wasm_bindgen_test]
    fn class_label_slovak_and_english() {
        assert_eq!(
            class_label("2026-12-02", "18:00", Lang::Sk),
            "St 02.12. 18:00"
        );
        assert_eq!(
            class_label("2026-12-03", "18:30", Lang::En),
            "Thu 12-03 18:30"
        );
        assert_eq!(class_label("bad", "18:00", Lang::Sk), "bad 18:00");
    }

    #[wasm_bindgen_test]
    fn free_label_counts_current_free_seats() {
        assert_eq!(free_label(18, 19, Lang::Sk), "volne 1/19");
        assert_eq!(free_label(0, 19, Lang::En), "free 19/19");
        assert_eq!(free_label(19, 19, Lang::Sk), "volne 0/19");
        assert_eq!(free_label(20, 19, Lang::Sk), "volne 0/19", "never negative");
    }

    #[wasm_bindgen_test]
    fn guests_suffix_by_count() {
        assert_eq!(guests_suffix(0, Lang::Sk), "");
        assert_eq!(guests_suffix(1, Lang::Sk), " (+1 host)");
        assert_eq!(guests_suffix(2, Lang::Sk), " (+2 hostia)");
        assert_eq!(guests_suffix(3, Lang::En), " (+3 guests)");
    }
}
