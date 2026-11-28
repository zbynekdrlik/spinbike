/// Each migration is (version, description, sql).
pub(crate) static MIGRATIONS: &[(i64, &str, &str)] = &[
    (1, "initial schema", V1_INITIAL_SCHEMA),
    (
        2,
        "card holder info and allow debit default",
        V2_CARD_HOLDER_INFO,
    ),
    (3, "card search_text column + index", V3_CARD_SEARCH_TEXT),
    (
        4,
        "monthly pass: valid_until + service seed",
        V4_MONTHLY_PASS,
    ),
    (
        5,
        "spin booking: bookings extended + persistent_bookings",
        V5_SPIN_BOOKING,
    ),
    (
        6,
        "seed 4 weekly spin classes + 2 instructors",
        V6_SEED_SPIN_CLASSES,
    ),
    (
        7,
        "transactions: soft-delete column",
        V7_TRANSACTIONS_SOFT_DELETE,
    ),
    (8, "services_dual_lang_kind", V8_SERVICES_DUAL_LANG_KIND),
    (
        9,
        "transactions: legacy_backfilled marker",
        V9_TRANSACTIONS_LEGACY_BACKFILL_MARKER,
    ),
    (
        10,
        "transactions: free-text note column",
        V10_TRANSACTIONS_NOTE_COLUMN,
    ),
    (
        11,
        "transactions: note length CHECK",
        V11_TRANSACTIONS_NOTE_CHECK,
    ),
    (
        12,
        "transactions: normalize legacy actions to new convention",
        V12_NORMALIZE_LEGACY_ACTIONS,
    ),
    (13, "users replace cards", V13_USERS_REPLACE_CARDS),
    (
        14,
        "rename monthly_pass label: Mesačný preplatok → Mesačná permanentka",
        V14_RENAME_MONTHLY_PASS_LABEL,
    ),
    (
        15,
        "users: soft-delete column + retire V13 (deleted) synthetic",
        V15_USERS_SOFT_DELETE,
    ),
    (
        16,
        "users.allow_self_entry + services.kind='single_entry' retag",
        V16_DOOR_SELF_ENTRY,
    ),
    (
        17,
        "login_tokens: invite+login magic-link tokens",
        V17_LOGIN_TOKENS,
    ),
    (
        18,
        "user_active_pass view: one canonical active-monthly-pass definition",
        V18_USER_ACTIVE_PASS_VIEW,
    ),
    (
        19,
        "schema_version: checksum column for tamper detection",
        V19_SCHEMA_VERSION_CHECKSUM,
    ),
    (
        20,
        "transactions: enforce active-pass invariant (valid_until => charge + monthly_pass)",
        V20_ACTIVE_PASS_INVARIANT_TRIGGER,
    ),
    (
        21,
        "login_tokens: widen purpose CHECK to include 'code' + attempts column",
        V21_LOGIN_CODE_TOKENS,
    ),
    (
        22,
        "login_tokens: widen purpose CHECK to include 'install' + last_used_at/revoked_at columns",
        V22_INSTALL_TOKENS,
    ),
    (
        23,
        "push notifications: subscriptions table + anti-spam notify log",
        V23_PUSH_NOTIFICATIONS,
    ),
    (
        24,
        "push_notify_log: sent_count column (max-2-per-episode anti-spam)",
        V24_PUSH_NOTIFY_LOG_SENT_COUNT,
    ),
    (
        25,
        "transactions: index on user_id (last_topup_amount + other existing per-user queries)",
        V25_TRANSACTIONS_USER_ID_INDEX,
    ),
    (
        26,
        "transactions: is_door_press column + backfill from note prefix (#328)",
        V26_TRANSACTIONS_IS_DOOR_PRESS,
    ),
    (
        27,
        "services: widen kind CHECK to include 'group_class' + retag Spinning (#329)",
        V27_SPINNING_GROUP_CLASS_KIND,
    ),
    (
        28,
        "users: auto_renew_pass flag (per-user opt-in for the daily contiguous pass renewal job, #374)",
        V28_USERS_AUTO_RENEW_PASS,
    ),
    (
        29,
        "settings: drop the dead center_name row (#380)",
        V29_DROP_CENTER_NAME_SETTING,
    ),
    (
        30,
        "instructors: Stopa/Vlada cleanup + Tue/Thu classes at 18:30 (#381)",
        V30_INSTRUCTORS_CLEANUP_TUE_THU_1830,
    ),
    (
        31,
        "bookings: reminded_at + cancel provenance + refund link (spinning rules, #382)",
        V31_BOOKINGS_REMINDER_CANCEL_REFUND,
    ),
    (
        32,
        "bookings: guests count + booking_guest_charges ledger link (host pays for guests, #389)",
        V32_BOOKING_GUESTS,
    ),
    (
        33,
        "bookings: freed_seen_at/freed_seen_by (staff ack of a customer-freed seat, #391)",
        V33_BOOKINGS_FREED_SEEN,
    ),
];

/// Post-condition checks `db::run_migrations` runs at the end of a
/// migration's own transaction — AFTER its SQL executes, BEFORE the
/// transaction commits (#339). Each entry is `(migration_version,
/// assertion_sql, failure_context)`: `assertion_sql` MUST be a scalar
/// query returning a single INTEGER count. If it comes back `0`, the
/// whole migration transaction rolls back (it was never committed) and
/// `run_migrations` bails with `failure_context` — instead of recording
/// the migration as applied while the outcome it depended on never
/// happened, silently.
///
/// V16 and V27 both retag a seeded `services` row by matching its
/// admin-editable `name_sk` (`UPDATE services SET kind = ... WHERE
/// name_sk = '...'`). Both migrations are already applied on production —
/// their SQL is checksum-frozen and can never be edited again
/// (`database-migrations.md`) — so the ONLY place left to guard against
/// "the owner renamed the row between merge and this migration's actual
/// run" is here, at the runner level, for any FUTURE fresh deploy. Without
/// this, the UPDATE would silently match zero rows with no other signal:
/// `routes/door.rs`'s self-entry lookup / `jobs/charger.rs`'s Spinning
/// price lookup would each `fetch_one` on a `kind` value that matches no
/// row, returning `RowNotFound` — for charger.rs that means every 4-hour
/// auto-charge tick errors out from then on, silently, until someone
/// notices no one got charged.
///
/// Confirmed against the real prod DB before writing this (read-only,
/// `sqlite3 /opt/spinbike/prod/spinbike.db`): exactly one
/// `kind='single_entry'` row (Fitness) and one `kind='group_class'` row
/// (Spinning) — both checks below pass against production data as it
/// exists today; this only ever fires on a FUTURE fresh migration run
/// where the pre-deploy rename race described above actually happened.
pub(crate) static MIGRATION_POSTCONDITIONS: &[(i64, &str, &str)] = &[
    (
        16,
        "SELECT COUNT(*) FROM services WHERE kind = 'single_entry'",
        "migration 16 (door self-entry) post-condition failed: its \
         `UPDATE services SET kind = 'single_entry' WHERE name_sk = 'Fitness'` matched zero rows. \
         The seeded Fitness service's Slovak name was most likely renamed before this migration \
         ran — routes/door.rs's self-entry lookup depends on exactly one kind='single_entry' row \
         existing. Fix: rename the service back to name_sk='Fitness' (or set kind='single_entry' \
         directly) via sqlite3/admin on the affected database, then retry. See issue #339.",
    ),
    (
        27,
        "SELECT COUNT(*) FROM services WHERE kind = 'group_class'",
        "migration 27 (services group_class kind) post-condition failed: its \
         `UPDATE services SET kind = 'group_class' WHERE name_sk = 'Spinning'` matched zero rows. \
         The seeded Spinning service's Slovak name was most likely renamed before this migration \
         ran — jobs/charger.rs's Spinning-price lookup depends on exactly one kind='group_class' \
         row existing, and will error on every 4-hour auto-charge tick until this is fixed. Fix: \
         rename the service back to name_sk='Spinning' (or set kind='group_class' directly) via \
         sqlite3/admin on the affected database, then retry. See issue #339.",
    ),
    (
        30,
        "SELECT COUNT(*) = 2 FROM class_templates \
         WHERE (id = 2 AND weekday = 1 AND start_time = '18:30') \
            OR (id = 4 AND weekday = 3 AND start_time = '18:30')",
        "migration 30 (instructors cleanup, #381) post-condition failed: templates 2 (Tue) and \
         4 (Thu) are not both at 18:30 afterwards — this database's class_templates ids do not \
         match the V6 seed layout (id 2 = Tuesday, id 4 = Thursday). Inspect class_templates, \
         set the Tue/Thu start_time to '18:30' by hand, then retry.",
    ),
];

const V1_INITIAL_SCHEMA: &str = r#"
CREATE TABLE users (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    email       TEXT    NOT NULL UNIQUE,
    password_hash TEXT,
    name        TEXT    NOT NULL,
    phone       TEXT,
    role        TEXT    NOT NULL DEFAULT 'customer',
    oauth_provider TEXT,
    oauth_id    TEXT,
    created_at  TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE cards (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    barcode     TEXT    NOT NULL UNIQUE,
    user_id     INTEGER REFERENCES users(id),
    blocked     INTEGER NOT NULL DEFAULT 0,
    credit      REAL    NOT NULL DEFAULT 0.0,
    allow_debit INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE services (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT    NOT NULL,
    default_price REAL    NOT NULL,
    active        INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE transactions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER REFERENCES users(id),
    card_id     INTEGER REFERENCES cards(id),
    staff_id    INTEGER REFERENCES users(id),
    service_id  INTEGER REFERENCES services(id),
    amount      REAL    NOT NULL,
    action      TEXT    NOT NULL,
    created_at  TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE instructors (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    name   TEXT    NOT NULL,
    active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE class_templates (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    weekday          INTEGER NOT NULL,
    start_time       TEXT    NOT NULL,
    duration_minutes INTEGER NOT NULL DEFAULT 60,
    instructor_id    INTEGER REFERENCES instructors(id),
    capacity         INTEGER NOT NULL DEFAULT 10,
    active           INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE class_cancellations (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    template_id  INTEGER NOT NULL REFERENCES class_templates(id),
    date         TEXT    NOT NULL,
    reason       TEXT,
    cancelled_by INTEGER REFERENCES users(id),
    created_at   TEXT    NOT NULL DEFAULT (datetime('now')),
    UNIQUE(template_id, date)
);

CREATE TABLE bookings (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    template_id INTEGER NOT NULL REFERENCES class_templates(id),
    date        TEXT    NOT NULL,
    user_id     INTEGER NOT NULL REFERENCES users(id),
    created_by  INTEGER REFERENCES users(id),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    cancelled_at TEXT
);

CREATE UNIQUE INDEX idx_bookings_active
    ON bookings(template_id, date, user_id)
    WHERE cancelled_at IS NULL;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Seed data
INSERT INTO services (name, default_price) VALUES ('Spinning', 5.0);
INSERT INTO services (name, default_price) VALUES ('Fitness', 5.0);

INSERT INTO settings (key, value) VALUES ('bike_count', '10');
INSERT INTO settings (key, value) VALUES ('center_name', 'Squash Centrum Smizany');
"#;

const V2_CARD_HOLDER_INFO: &str = r#"
ALTER TABLE cards ADD COLUMN first_name TEXT;
ALTER TABLE cards ADD COLUMN last_name TEXT;
ALTER TABLE cards ADD COLUMN company TEXT;
ALTER TABLE cards ADD COLUMN phone TEXT;
UPDATE cards SET allow_debit = 1;
"#;

// Adds a normalized search column so staff can find "Zbyněk" by typing "zbyne".
// Populated by Rust (via backfill_search_text) after the ALTER runs, since
// SQLite can't strip diacritics natively.
const V3_CARD_SEARCH_TEXT: &str = r#"
ALTER TABLE cards ADD COLUMN search_text TEXT NOT NULL DEFAULT '';
CREATE INDEX idx_cards_search_text ON cards(search_text);
"#;

// Monthly pass (Casova karta): records the pass expiry date on the purchase
// transaction row. NULL for every transaction except monthly-pass charges.
// Service is seeded idempotently so re-running migrations is safe.
const V4_MONTHLY_PASS: &str = r#"
ALTER TABLE transactions ADD COLUMN valid_until TEXT;
INSERT OR IGNORE INTO services (name, default_price, active) VALUES ('Monthly pass', 35.0, 1);
"#;

// Spin booking: extends bookings with card/charge columns and adds
// persistent_bookings for recurring class subscriptions.
const V5_SPIN_BOOKING: &str = r#"
ALTER TABLE bookings ADD COLUMN card_id INTEGER REFERENCES cards(id);
ALTER TABLE bookings ADD COLUMN source TEXT NOT NULL DEFAULT 'manual';
ALTER TABLE bookings ADD COLUMN charged_at TEXT;
ALTER TABLE bookings ADD COLUMN charge_transaction_id INTEGER REFERENCES transactions(id);

UPDATE bookings
  SET card_id = (SELECT c.id FROM cards c WHERE c.user_id = bookings.user_id LIMIT 1)
  WHERE card_id IS NULL;

CREATE TABLE IF NOT EXISTS persistent_bookings (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    card_id     INTEGER NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    template_id INTEGER NOT NULL REFERENCES class_templates(id) ON DELETE CASCADE,
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    ended_at    TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_persistent_bookings_card_id_template_id_active
    ON persistent_bookings(card_id, template_id)
    WHERE ended_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_bookings_uncharged_future
    ON bookings(date, charged_at)
    WHERE cancelled_at IS NULL AND charged_at IS NULL;
"#;

// Seed 2 instructors and 4 weekly Mon-Thu 18:00 class templates.
// All inserts are conditional so re-running migrations is a no-op.
const V6_SEED_SPIN_CLASSES: &str = r#"
INSERT INTO instructors (name, active)
SELECT 'Stevo', 1 WHERE NOT EXISTS (SELECT 1 FROM instructors WHERE name='Stevo');
INSERT INTO instructors (name, active)
SELECT 'Vlada', 1 WHERE NOT EXISTS (SELECT 1 FROM instructors WHERE name='Vlada');

INSERT INTO class_templates (weekday, start_time, duration_minutes, instructor_id, capacity, active)
SELECT 0, '18:00', 60, (SELECT id FROM instructors WHERE name='Stevo'), 19, 1
WHERE NOT EXISTS (SELECT 1 FROM class_templates WHERE weekday=0 AND start_time='18:00');

INSERT INTO class_templates (weekday, start_time, duration_minutes, instructor_id, capacity, active)
SELECT 1, '18:00', 60, (SELECT id FROM instructors WHERE name='Vlada'), 19, 1
WHERE NOT EXISTS (SELECT 1 FROM class_templates WHERE weekday=1 AND start_time='18:00');

INSERT INTO class_templates (weekday, start_time, duration_minutes, instructor_id, capacity, active)
SELECT 2, '18:00', 60, (SELECT id FROM instructors WHERE name='Stevo'), 19, 1
WHERE NOT EXISTS (SELECT 1 FROM class_templates WHERE weekday=2 AND start_time='18:00');

INSERT INTO class_templates (weekday, start_time, duration_minutes, instructor_id, capacity, active)
SELECT 3, '18:00', 60, (SELECT id FROM instructors WHERE name='Vlada'), 19, 1
WHERE NOT EXISTS (SELECT 1 FROM class_templates WHERE weekday=3 AND start_time='18:00');
"#;

const V7_TRANSACTIONS_SOFT_DELETE: &str = r#"
ALTER TABLE transactions ADD COLUMN deleted_at TEXT;
"#;

const V8_SERVICES_DUAL_LANG_KIND: &str = r#"
-- The CREATE_NEW + INSERT + DROP + RENAME pattern requires foreign-key
-- enforcement to be OFF for the duration of the migration. The migration
-- runner (db::run_migrations) handles that toggle around the transaction.
-- INSERT INTO services_new ... SELECT id, ... preserves the original ids,
-- so transactions.service_id refs continue to resolve after the rename.

CREATE TABLE services_new (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          TEXT    NOT NULL DEFAULT 'generic'
                  CHECK (kind IN ('generic', 'monthly_pass')),
    name_sk       TEXT    NOT NULL,
    name_en       TEXT    NOT NULL,
    default_price REAL    NOT NULL,
    active        INTEGER NOT NULL DEFAULT 1
);

INSERT INTO services_new (id, kind, name_sk, name_en, default_price, active)
SELECT id,
       CASE WHEN name = 'Monthly pass' THEN 'monthly_pass' ELSE 'generic' END,
       CASE name WHEN 'Spinning' THEN 'Spinning'
                 WHEN 'Fitness' THEN 'Fitness'
                 WHEN 'Monthly pass' THEN 'Mesačný preplatok'
                 ELSE name END,
       CASE name WHEN 'Spinning' THEN 'Spinning'
                 WHEN 'Fitness' THEN 'Fitness'
                 WHEN 'Monthly pass' THEN 'Monthly pass'
                 ELSE name END,
       default_price, active
FROM services;

DROP TABLE services;
ALTER TABLE services_new RENAME TO services;

CREATE UNIQUE INDEX idx_services_monthly_pass
    ON services(kind) WHERE kind = 'monthly_pass';

INSERT OR IGNORE INTO services (kind, name_sk, name_en, default_price, active)
VALUES ('generic', 'Občerstvenie',     'Refreshments',        0.0, 1),
       ('generic', 'Doplnky výživy',   'Supplements',         0.0, 1),
       ('generic', 'Aktivácia karty',  'Card activation fee', 0.0, 1);
"#;

const V9_TRANSACTIONS_LEGACY_BACKFILL_MARKER: &str = r#"
ALTER TABLE transactions ADD COLUMN legacy_backfilled INTEGER NOT NULL DEFAULT 0;
"#;

const V10_TRANSACTIONS_NOTE_COLUMN: &str = r#"
ALTER TABLE transactions ADD COLUMN note TEXT;
"#;

const V11_TRANSACTIONS_NOTE_CHECK: &str = r#"
-- Defense-in-depth (#28): server already validates note ≤ 200 chars at
-- every entry point. This adds the same constraint at the DB level so a
-- direct sqlite3 write — or a future endpoint that forgets to validate —
-- cannot store an unbounded string.
--
-- SQLite cannot ALTER TABLE to add CHECK constraints on existing columns.
-- Use the CREATE_NEW + INSERT + DROP + RENAME pattern (V8 precedent).
-- Migration runner toggles PRAGMA foreign_keys around the transaction;
-- bookings.charge_transaction_id FK reattaches by name after RENAME.
--
-- Column list mirrors V1 + V4 (valid_until) + V7 (deleted_at) + V9
-- (legacy_backfilled) + V10 (note). Keep types and defaults identical.
-- length() on TEXT counts UTF-8 codepoints, matching the server's
-- chars().count() semantic.

CREATE TABLE transactions_new (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id           INTEGER REFERENCES users(id),
    card_id           INTEGER REFERENCES cards(id),
    staff_id          INTEGER REFERENCES users(id),
    service_id        INTEGER REFERENCES services(id),
    amount            REAL    NOT NULL,
    action            TEXT    NOT NULL,
    created_at        TEXT    NOT NULL DEFAULT (datetime('now')),
    valid_until       TEXT,
    deleted_at        TEXT,
    legacy_backfilled INTEGER NOT NULL DEFAULT 0,
    note              TEXT    CHECK (note IS NULL OR length(note) <= 200)
);

INSERT INTO transactions_new (
    id, user_id, card_id, staff_id, service_id, amount, action, created_at,
    valid_until, deleted_at, legacy_backfilled, note
)
SELECT
    id, user_id, card_id, staff_id, service_id, amount, action, created_at,
    valid_until, deleted_at, legacy_backfilled, note
FROM transactions;

DROP TABLE transactions;
ALTER TABLE transactions_new RENAME TO transactions;
"#;

// Normalize legacy positive-magnitude + signed-by-action transaction rows to
// the new signed-amount + neutral-action convention used by spinbike_core::
// reports::classify. Pre-rewrite, the MS Access importer wrote action='debit'
// (positive amount) for spends and action='credit'/'activation' (positive
// amount) for top-ups. The classifier only knows 'charge' (negative) /
// 'topup' (positive) / 'visit' (zero), so legacy rows mis-rendered as TopUp
// regardless of whether they were debits or credits. This migration mutates
// every legacy row to the new vocabulary; subsequent runs are no-ops because
// the action-name guards no longer match anything.
//
// Each statement is independently idempotent — re-running this migration
// finds zero matching rows after the first successful pass.
//
// The runner at crate::db::mod (file db/mod.rs) runs every migration inside
// a single tx, so BEGIN/COMMIT are intentionally omitted here.
const V12_NORMALIZE_LEGACY_ACTIONS: &str = r#"
UPDATE transactions SET action='charge', amount = -amount
  WHERE action='debit' AND amount > 0;

UPDATE transactions SET action='visit'
  WHERE action='debit' AND amount = 0 AND valid_until IS NULL;

UPDATE transactions SET action='charge'
  WHERE action='debit' AND amount = 0 AND valid_until IS NOT NULL;

UPDATE transactions SET action='charge'
  WHERE action='credit' AND amount < 0;

UPDATE transactions SET action='topup'
  WHERE action='credit';

UPDATE transactions SET action='topup'
  WHERE action='activation';

-- storno rows (void of a prior transaction) are NOT mutated. The classifier
-- maps action='storno' to EventKind::Other regardless of amount sign, so the
-- ~64 historical refund rows render as Other instead of TopUp without losing
-- the void semantic. See spinbike_core::reports::classify.
"#;

// Drop `cards` as a first-class entity; promote its data into `users`.
//
// The migration runner (db::run_migrations) toggles `PRAGMA foreign_keys = OFF`
// before BEGIN and `ON` after COMMIT. No inline PRAGMA lines are needed here.
//
// Step order matters:
//   1. Recreate users (email nullable, new columns).
//   2. Promote linked-card data into existing user rows.
//   3. Insert unlinked legacy cards as new users (email=NULL).
//   4. Backfill cards.user_id for the freshly-created users.
//   5. Backfill transactions.user_id from cards.
//   6. Recreate transactions (drop card_id, user_id NOT NULL).
//   7. Recreate bookings (drop card_id) + restore indexes.
//   7b. Migrate persistent_bookings card_id → user_id (cards still exists here).
//   8. Drop cards.
const V13_USERS_REPLACE_CARDS: &str = r#"
-- 1. Recreate users with email nullable + new columns
CREATE TABLE users_new (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    email           TEXT    UNIQUE,
    name            TEXT    NOT NULL DEFAULT '(no name)',
    password_hash   TEXT,
    phone           TEXT,
    company         TEXT,
    role            TEXT    NOT NULL DEFAULT 'customer',
    oauth_provider  TEXT,
    oauth_id        TEXT,
    credit          REAL    NOT NULL DEFAULT 0.0,
    card_code       TEXT,
    blocked         INTEGER NOT NULL DEFAULT 0,
    allow_debit     INTEGER NOT NULL DEFAULT 0,
    search_text     TEXT,
    created_at      TEXT    NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO users_new (id, email, name, password_hash, phone, role,
                       oauth_provider, oauth_id, created_at)
SELECT id, email, COALESCE(NULLIF(TRIM(name),''), '(no name)'),
       password_hash, phone, role, oauth_provider, oauth_id, created_at
  FROM users;

DROP TABLE users;
ALTER TABLE users_new RENAME TO users;

CREATE UNIQUE INDEX idx_users_card_code ON users(card_code) WHERE card_code IS NOT NULL;
CREATE INDEX        idx_users_search_text ON users(search_text) WHERE search_text IS NOT NULL;

-- 2. Promote linked cards into existing users rows
UPDATE users SET
    credit      = (SELECT credit      FROM cards WHERE cards.user_id = users.id),
    card_code   = (SELECT barcode     FROM cards WHERE cards.user_id = users.id),
    blocked     = (SELECT blocked     FROM cards WHERE cards.user_id = users.id),
    allow_debit = (SELECT allow_debit FROM cards WHERE cards.user_id = users.id),
    company     = (SELECT company     FROM cards WHERE cards.user_id = users.id),
    search_text = (SELECT search_text FROM cards WHERE cards.user_id = users.id),
    name        = COALESCE(
                    NULLIF(TRIM((SELECT TRIM(COALESCE(first_name,'') || ' ' || COALESCE(last_name,''))
                                  FROM cards WHERE cards.user_id = users.id)), ''),
                    users.name),
    phone       = COALESCE(users.phone,
                           (SELECT phone FROM cards WHERE cards.user_id = users.id))
 WHERE EXISTS (SELECT 1 FROM cards WHERE cards.user_id = users.id);

-- 3. Insert one users row per unlinked legacy card (email=NULL, name placeholder if blank)
INSERT INTO users (email, name, phone, role, credit, card_code,
                   blocked, allow_debit, company, search_text, created_at)
SELECT
    NULL,
    COALESCE(NULLIF(TRIM(COALESCE(c.first_name,'') || ' ' || COALESCE(c.last_name,'')), ''),
             '(no name)'),
    c.phone, 'customer', c.credit, c.barcode, c.blocked,
    c.allow_debit, c.company, c.search_text, c.created_at
FROM cards c WHERE c.user_id IS NULL;

-- 4. Backfill cards.user_id for the freshly-created users (so step 5 maps cleanly)
UPDATE cards SET user_id = (SELECT id FROM users WHERE users.card_code = cards.barcode)
 WHERE user_id IS NULL;

-- 5. Backfill transactions.user_id where missing — first via card join, then via orphan fallback.
--    Production data contains some transaction rows whose user_id IS NULL AND
--    card_id either IS NULL OR points to a card row whose user_id remained NULL
--    after step 4 (e.g. legacy import + later card-row deletion). Step 6 needs
--    a non-null user_id for every row, so we insert a synthetic '(deleted)'
--    user and assign every still-NULL row to it. This preserves history rather
--    than dropping rows.
UPDATE transactions
   SET user_id = (SELECT user_id FROM cards WHERE cards.id = transactions.card_id)
 WHERE user_id IS NULL AND card_id IS NOT NULL;

INSERT INTO users (email, name, role)
SELECT NULL, '(deleted)', 'customer'
 WHERE EXISTS (SELECT 1 FROM transactions WHERE user_id IS NULL)
    OR EXISTS (SELECT 1 FROM persistent_bookings pb
                LEFT JOIN cards c ON c.id = pb.card_id
                WHERE c.user_id IS NULL);

UPDATE transactions
   SET user_id = (SELECT id FROM users WHERE name = '(deleted)' ORDER BY id DESC LIMIT 1)
 WHERE user_id IS NULL;

-- 6. Recreate transactions without card_id (and user_id NOT NULL)
--    Preserves all columns from V11 (valid_until, deleted_at, legacy_backfilled, note).
CREATE TABLE transactions_new (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id           INTEGER NOT NULL REFERENCES users(id),
    staff_id          INTEGER REFERENCES users(id),
    service_id        INTEGER REFERENCES services(id),
    amount            REAL    NOT NULL,
    action            TEXT    NOT NULL,
    valid_until       TEXT,
    deleted_at        TEXT,
    legacy_backfilled INTEGER NOT NULL DEFAULT 0,
    note              TEXT CHECK (note IS NULL OR length(note) <= 200),
    created_at        TEXT    NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO transactions_new
       (id, user_id, staff_id, service_id, amount, action,
        valid_until, deleted_at, legacy_backfilled, note, created_at)
SELECT id, user_id, staff_id, service_id, amount, action,
       valid_until, deleted_at, legacy_backfilled, note, created_at
  FROM transactions;

DROP TABLE transactions;
ALTER TABLE transactions_new RENAME TO transactions;

-- 7. Recreate bookings without card_id (preserve all other columns)
CREATE TABLE bookings_new (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    template_id           INTEGER NOT NULL REFERENCES class_templates(id),
    date                  TEXT    NOT NULL,
    user_id               INTEGER NOT NULL REFERENCES users(id),
    created_by            INTEGER REFERENCES users(id),
    source                TEXT    NOT NULL DEFAULT 'manual',
    charged_at            TEXT,
    charge_transaction_id INTEGER REFERENCES transactions(id),
    created_at            TEXT    NOT NULL DEFAULT (datetime('now')),
    cancelled_at          TEXT
);

INSERT INTO bookings_new
       (id, template_id, date, user_id, created_by, source,
        charged_at, charge_transaction_id, created_at, cancelled_at)
SELECT id, template_id, date, user_id, created_by, source,
       charged_at, charge_transaction_id, created_at, cancelled_at
  FROM bookings;

DROP TABLE bookings;
ALTER TABLE bookings_new RENAME TO bookings;

CREATE UNIQUE INDEX idx_bookings_active
    ON bookings(template_id, date, user_id)
    WHERE cancelled_at IS NULL;

CREATE INDEX idx_bookings_uncharged_future
    ON bookings(date, charged_at)
    WHERE cancelled_at IS NULL AND charged_at IS NULL;

-- 7b. Migrate persistent_bookings: swap card_id → user_id (via cards join)
--     Must happen BEFORE step 8 (DROP TABLE cards) while cards still exists.
CREATE TABLE persistent_bookings_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    template_id INTEGER NOT NULL REFERENCES class_templates(id) ON DELETE CASCADE,
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    ended_at    TEXT
);

INSERT INTO persistent_bookings_new (id, user_id, template_id, created_at, ended_at)
SELECT pb.id,
       COALESCE(c.user_id,
                (SELECT id FROM users WHERE name = '(deleted)' ORDER BY id DESC LIMIT 1)),
       pb.template_id, pb.created_at, pb.ended_at
  FROM persistent_bookings pb
  LEFT JOIN cards c ON c.id = pb.card_id;

DROP TABLE persistent_bookings;
ALTER TABLE persistent_bookings_new RENAME TO persistent_bookings;

CREATE UNIQUE INDEX idx_persistent_bookings_user_id_template_id_active
    ON persistent_bookings(user_id, template_id)
    WHERE ended_at IS NULL;

-- 8. Drop cards
DROP TABLE cards;
"#;

const V14_RENAME_MONTHLY_PASS_LABEL: &str = r#"
-- Issue #50: 'preplatok' means overpayment, not pass. Correct Slovak word
-- for a gym pass is 'permanentka' (feminine), so the adjective also flips:
-- 'Mesačná' not 'Mesačný'. Idempotent on already-migrated DBs: any subsequent run matches zero rows
-- (V8 seeds the old label; V14 renames it; the second invocation finds nothing).
UPDATE services
SET name_sk = 'Mesačná permanentka'
WHERE name_sk = 'Mesačný preplatok';
"#;

const V15_USERS_SOFT_DELETE: &str = r#"
-- Issue #56: soft-delete column on users + retire V13 (deleted) placeholder.
-- Adds users.deleted_at; every existing user-listing query in db/users.rs
-- gains `WHERE u.deleted_at IS NULL` in Task 4 of this plan. Per-user-history
-- endpoints intentionally do NOT add the filter so a deep link still renders
-- the row's history.
--
-- Side effect (closes #68): V13 inserted a synthetic '(deleted)' customer to
-- keep orphan transactions referenceable. Set its deleted_at so it stops
-- surfacing in search/dropdowns/reports. Transactions stay attached.
ALTER TABLE users ADD COLUMN deleted_at TEXT;

UPDATE users
   SET deleted_at = datetime('now')
 WHERE name = '(deleted)' AND deleted_at IS NULL;
"#;

// V16: per-user opt-in flag for self-service door entry + widen services.kind
// to include 'single_entry' and re-tag the seeded 'Fitness' row.
//
// SQLite cannot widen a CHECK constraint in place, so we re-create the
// services table. Pattern mirrors V8_SERVICES_DUAL_LANG_KIND and
// V11_TRANSACTIONS_NOTE_CHECK. The runner (db::run_migrations) toggles
// PRAGMA foreign_keys around the transaction; no inline PRAGMA here.
//
// Re-creating services drops and re-adds the partial unique index on
// kind='monthly_pass' as well — without this, a second monthly_pass row
// could slip in between v8 and the next index creation.
const V16_DOOR_SELF_ENTRY: &str = r#"
-- 1. Per-user opt-in flag for self-service door entry.
ALTER TABLE users ADD COLUMN allow_self_entry INTEGER NOT NULL DEFAULT 0;

-- 2. Widen services.kind CHECK to include 'single_entry'.
CREATE TABLE services_new (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          TEXT    NOT NULL DEFAULT 'generic'
                  CHECK (kind IN ('generic', 'monthly_pass', 'single_entry')),
    name_sk       TEXT    NOT NULL,
    name_en       TEXT    NOT NULL,
    default_price REAL    NOT NULL,
    active        INTEGER NOT NULL DEFAULT 1
);

INSERT INTO services_new (id, kind, name_sk, name_en, default_price, active)
SELECT id, kind, name_sk, name_en, default_price, active
  FROM services;

DROP TABLE services;
ALTER TABLE services_new RENAME TO services;

-- 3. Re-create partial unique index on kind='monthly_pass'.
CREATE UNIQUE INDEX idx_services_monthly_pass
    ON services(kind) WHERE kind = 'monthly_pass';

-- 4. Re-tag the seeded Fitness row so the door route can look it up by
--    kind alone (name is i18n-mutable; kind is the stable handle).
UPDATE services
   SET kind = 'single_entry'
 WHERE name_sk = 'Fitness';
"#;

// V17: magic-link tokens for passwordless customer onboarding + recovery (#108).
//
// One row per issued token. The RAW token (32 random bytes, base64url) is sent
// only inside the emailed link; the DB stores ONLY its SHA-256 hex, so a DB
// read never exposes a usable token. `token_hash` is UNIQUE (a hash collision
// or a duplicate insert is rejected). `purpose` is CHECK-constrained to the two
// flows: 'invite' (14-day onboarding link) and 'login' (24-hour recovery link).
// Redemption is enforced atomically at redemption time in
// db::login_tokens::redeem (as of #246, invite/login tokens are re-redeemable
// for a short grace window after first use — see that module's doc comment
// for the exact current predicate). Idempotent (IF NOT EXISTS) like every
// migration.
const V17_LOGIN_TOKENS: &str = r#"
CREATE TABLE IF NOT EXISTS login_tokens (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER NOT NULL REFERENCES users(id),
    token_hash  TEXT    NOT NULL UNIQUE,
    purpose     TEXT    NOT NULL CHECK (purpose IN ('invite','login')),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    expires_at  TEXT    NOT NULL,
    used_at     TEXT
);

CREATE INDEX IF NOT EXISTS idx_login_tokens_user ON login_tokens(user_id);
"#;

// V18: canonical "active monthly pass" definition (#159).
//
// "Does user X hold a monthly pass?" was re-implemented in 6+ places with THREE
// incompatible predicates. The T-4h charger's copy (jobs/charger.rs) omitted
// `deleted_at IS NULL`, so a VOIDED pass still read as active THERE — the
// charger wrote a zero-amount visit and SKIPPED the credit debit, handing the
// customer a free visit they should have paid for (a real money defect that
// also disagreed with what my_balance showed the same customer).
//
// This view is the ONE canonical source of truth: per user, the LATEST
// non-voided monthly-pass purchase (its transaction id + expiry date). Callers
// apply their OWN as-of comparison against `valid_until` (the charger vs the
// booking's date, my_balance vs now), so the "as-of" stays a caller concern
// while the "which row even counts as a pass" predicate lives here exactly once.
//
// Predicate mirrors my_balance's strict form: action='charge' AND the row's
// service is THE monthly_pass service (kind='monthly_pass') AND valid_until is
// present AND the row is not voided. Ties are broken latest-first by
// (valid_until DESC, id DESC) — identical to the `ORDER BY … LIMIT 1` the
// previous correlated subqueries used.
//
// This predicate is STRICTER than the sibling queries' old one (any service,
// no action filter) — safe only because, empirically, every valid_until row
// ever written is already a monthly_pass charge (the only code path that sets
// valid_until is routes/payments.rs::sell_pass, which always uses this
// service+action). Verified directly against the live prod DB on 2026-07-10:
// 0 of 4671 valid_until rows diverge between the old and new predicate, and 0
// of the ~1000 multi-pass users have a different "latest pass" winner. This is
// an APPLICATION-LEVEL invariant, not a schema-enforced one (no CHECK/trigger
// ties valid_until to this service+action) — see #179 for hardening options
// (a CHECK constraint, plus routes/door.rs's still-un-migrated 7th copy of
// this predicate and a date-vs-datetime boundary inconsistency between
// my_balance/door.rs and the charger). Switching the sibling queries onto this view is
// therefore behaviour-preserving on all data observed to date; the only
// INTENDED behaviour change is the charger now correctly excludes voided
// passes.
//
// GOTCHA for future migrations: this view references `services` AND
// `transactions`. SQLite validates a dependent view's stored SQL during
// ALTER TABLE ... RENAME, so a FUTURE migration that needs the V8/V11/V16
// DROP-TABLE + CREATE-new + INSERT + RENAME rebuild pattern on EITHER of
// those two tables must `DROP VIEW user_active_pass` before the rebuild and
// re-run this exact CREATE VIEW statement after, inside the same migration
// transaction — otherwise the RENAME fails with "no such table: main.services"
// (or `main.transactions`). See db::migrations::tests::
// v8_drop_rename_pattern_works_with_fk_child_rows for a worked example.
const V18_USER_ACTIVE_PASS_VIEW: &str = r#"
CREATE VIEW IF NOT EXISTS user_active_pass AS
SELECT user_id, pass_tx_id, valid_until
FROM (
    SELECT t.user_id     AS user_id,
           t.id          AS pass_tx_id,
           t.valid_until AS valid_until,
           ROW_NUMBER() OVER (
               PARTITION BY t.user_id
               ORDER BY t.valid_until DESC, t.id DESC
           ) AS rn
    FROM transactions t
    WHERE t.action = 'charge'
      AND t.service_id = (SELECT id FROM services WHERE kind = 'monthly_pass')
      AND t.valid_until IS NOT NULL
      AND t.deleted_at IS NULL
)
WHERE rn = 1;
"#;

// V19: checksum column on schema_version, for tamper detection (#170).
//
// The hand-rolled runner in db/mod.rs previously gated solely on the integer
// `version` — if someone edited an ALREADY-APPLIED migration's SQL const
// after it shipped, the apply loop would silently skip it (`version <=
// current_version`) with zero detection. This mirrors the one real gap vs
// sqlx's built-in directory migrator (which records + checks a checksum per
// migration file).
//
// Additive + nullable: runs through the existing apply loop like any other
// migration, no special-casing. `run_migrations` (db/mod.rs) computes a
// SHA-256 hex digest of each migration's SQL body and, after the apply loop,
// walks every migration up to the current version: a NULL checksum (a
// pre-upgrade row, or one just applied in this same run — the ALTER above
// only takes effect partway through a fresh-install loop, so the mid-loop
// INSERT deliberately does NOT set it) gets backfilled from the CURRENT
// const; a non-NULL checksum that no longer matches the const means the
// migration was edited after being applied, and `run_migrations` returns an
// `Err` that propagates out of `main()` — the server refuses to boot rather
// than run against a schema that no longer matches what shipped.
const V19_SCHEMA_VERSION_CHECKSUM: &str = r#"
ALTER TABLE schema_version ADD COLUMN checksum TEXT;
"#;

// V20: enforce the active-pass invariant at the schema level (#204).
//
// The `user_active_pass` view (V18) and everything built on it (my_balance, the
// door route, staff user lists, negative-balance) treat a row as a monthly pass
// iff `action='charge' AND service_id = the kind='monthly_pass' service AND
// valid_until IS NOT NULL`. That "which row even counts as a pass" predicate was
// an APPLICATION-LEVEL invariant only — nothing at the DB level stopped a future
// write path from setting valid_until on a non-monthly_pass-charge row, which
// would then silently VANISH from the view (and thus from every consumer). This
// is defence-in-depth, not a live-bug fix: verified during #178/#179, 0 of 4671
// live prod rows violate the invariant, so the trigger has nothing to reject
// retroactively — it only guards FUTURE inserts.
//
// Mechanism — trigger, not CHECK. A same-row CHECK could express
// `valid_until IS NULL OR action='charge'`, but the cross-table half (the
// service must be kind='monthly_pass') CANNOT be a CHECK: SQLite forbids
// subqueries referencing other tables inside a CHECK body. A BEFORE INSERT
// trigger can, and covers the whole invariant in one place, so we ship the
// trigger alone rather than pay the table-rebuild cost a redundant CHECK would
// require (SQLite has no ALTER TABLE ADD CONSTRAINT; adding a CHECK to an
// existing table means the V8/V11/V16 rebuild dance).
//
// INSERT-only is sufficient. The only post-insert writer of valid_until is
// routes/transactions.rs::patch_valid_until, and it is gated to re-date a row
// that ALREADY qualifies (it 400s unless the row's valid_until is currently
// non-NULL — i.e. an existing pass), so it can never introduce a NEW violation;
// no code path ever UPDATEs `action` or `service_id` on an existing row. A
// BEFORE INSERT trigger therefore closes every way a violating row could appear.
//
// `CREATE TRIGGER` is standalone DDL — NOT an ALTER TABLE — so it does not need
// the V8/V11/V16 DROP-TABLE + CREATE-new + INSERT + RENAME rebuild pattern, and
// the `user_active_pass` view does not have to be dropped/recreated here (no
// table is renamed). The runner executes each migration via `sqlx::raw_sql`, so
// the semicolons inside the trigger body are parsed by SQLite itself (#73).
//
// GOTCHA this trigger INTRODUCES (same class as the V18 view): its body
// references `services`, so any FUTURE migration that rebuilds `services` OR
// `transactions` via the DROP-TABLE + CREATE-new + INSERT + RENAME pattern must
// `DROP TRIGGER enforce_active_pass_invariant` BEFORE the rebuild and re-run
// this const AFTER the RENAME, inside the same migration transaction — otherwise
// SQLite reparses the trigger mid-rename and the RENAME fails with "no such
// table: main.services". Worked pattern: db::migrations::tests::
// v8_drop_rename_pattern_works_with_fk_child_rows.
//
// The `SELECT RAISE(ABORT, ...) WHERE <violation>` idiom aborts the insert only
// when the WHERE matches (a violation); for a compliant row the SELECT yields no
// row, RAISE is never evaluated, and the insert proceeds.
const V20_ACTIVE_PASS_INVARIANT_TRIGGER: &str = r#"
CREATE TRIGGER IF NOT EXISTS enforce_active_pass_invariant
BEFORE INSERT ON transactions
WHEN NEW.valid_until IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'valid_until requires action=charge and a monthly_pass service')
    WHERE NEW.action != 'charge'
       OR NOT EXISTS (
            SELECT 1 FROM services
            WHERE id = NEW.service_id AND kind = 'monthly_pass'
       );
END;
"#;

// V21: 6-digit email login code (#227).
//
// Adds a third member to the passwordless login family: a short numeric code
// the user types INSIDE the installed PWA. On iOS a home-screen web app has
// storage partitioned from Safari and a magic link always re-opens in Safari,
// so magic links alone can never close the "installed-PWA logged-out loop" —
// only a code entered entirely inside the app can. The code reuses this same
// login_tokens table: a `purpose='code'` row stores the SHA-256 hash of
// `"{user_id}:{code}"` (the per-user salt keeps token_hash globally UNIQUE even
// when two users are issued the same 6-digit value, and binds a code to its own
// account), TTL 10 minutes, single-use at redemption.
//
// Two schema changes, both needing the table rebuild:
//   1. Widen the `purpose` CHECK from ('invite','login') to add 'code'. SQLite
//      cannot ALTER a CHECK constraint in place, so the whole table is
//      re-created — the exact DROP-new + INSERT + RENAME pattern of V8/V11/V16.
//   2. Add `attempts` — the per-code failed-verify counter. 6 digits is
//      guessable, so the code is invalidated after 5 wrong verifies (mandatory
//      low-entropy hardening). Declared inline in the rebuilt table.
//
// Unlike a future `services`/`transactions` rebuild, login_tokens is referenced
// by NO view or trigger (V18's user_active_pass and V20's
// enforce_active_pass_invariant both reference services/transactions only), so
// this rebuild needs no DROP VIEW/TRIGGER dance. No other table holds an FK INTO
// login_tokens either, so the runner's PRAGMA foreign_keys=OFF around the
// rebuild fully covers it. The INSERT lists every V17 column explicitly and
// omits `attempts`, so pre-existing rows adopt its DEFAULT 0.
const V21_LOGIN_CODE_TOKENS: &str = r#"
CREATE TABLE login_tokens_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER NOT NULL REFERENCES users(id),
    token_hash  TEXT    NOT NULL UNIQUE,
    purpose     TEXT    NOT NULL CHECK (purpose IN ('invite','login','code')),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    expires_at  TEXT    NOT NULL,
    used_at     TEXT,
    attempts    INTEGER NOT NULL DEFAULT 0
);

INSERT INTO login_tokens_new (id, user_id, token_hash, purpose, created_at, expires_at, used_at)
SELECT id, user_id, token_hash, purpose, created_at, expires_at, used_at
  FROM login_tokens;

DROP TABLE login_tokens;
ALTER TABLE login_tokens_new RENAME TO login_tokens;

CREATE INDEX IF NOT EXISTS idx_login_tokens_user ON login_tokens(user_id);
"#;

// V22: long-lived, multi-use install credential (#261, round-5 belt-and-braces).
//
// Round 4 (#258) baked a plain `purpose='login'` token (24h TTL, single-use
// via `used_at`) into the manifest `start_url` — but the installed home-screen
// icon opens that SAME url on EVERY launch, forever, not just the first. A
// single-use 24h token is guaranteed dead by launch #2 (or #1, if the icon
// sits unopened for a day) — confirmed on prod: two mints for user 465,
// neither token ever redeemed.
//
// Two schema changes, both needing the table rebuild (SQLite can't ALTER a
// CHECK constraint in place — same DROP-new + INSERT + RENAME pattern as
// V8/V11/V16/V21):
//   1. Widen `purpose` CHECK to add 'install'.
//   2. Add `last_used_at` (redeem no longer stamps `used_at` for this purpose
//      — it stays NULL forever for an install token, so "used" and "redeemed
//      at least once" are properly distinguishable) and `revoked_at` (the
//      admin "Odhlasit zariadenia" action + the 5-token-per-user cap's
//      oldest-eviction both set this instead of deleting the row).
//
// No view/trigger references login_tokens (same as V21 — see the
// db-migrations skill), so this rebuild needs no DROP-VIEW/TRIGGER dance.
const V22_INSTALL_TOKENS: &str = r#"
CREATE TABLE login_tokens_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER NOT NULL REFERENCES users(id),
    token_hash  TEXT    NOT NULL UNIQUE,
    purpose     TEXT    NOT NULL CHECK (purpose IN ('invite','login','code','install')),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    expires_at  TEXT    NOT NULL,
    used_at     TEXT,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_used_at TEXT,
    revoked_at  TEXT
);

INSERT INTO login_tokens_new (id, user_id, token_hash, purpose, created_at, expires_at, used_at, attempts)
SELECT id, user_id, token_hash, purpose, created_at, expires_at, used_at, attempts
  FROM login_tokens;

DROP TABLE login_tokens;
ALTER TABLE login_tokens_new RENAME TO login_tokens;

CREATE INDEX IF NOT EXISTS idx_login_tokens_user ON login_tokens(user_id);
"#;

// V23: PWA push notifications (#264) — low-credit / pass-expiring reminders.
//
// Two brand-new tables, both plain `CREATE TABLE IF NOT EXISTS` — no rebuild
// dance needed (that pattern is only for ALTERing an EXISTING table's CHECK
// constraint; see the V8/V11/V16/V21/V22 rebuilds above).
//
//   - `push_subscriptions`: one row per browser subscription (a user may
//     have several — multiple devices). `endpoint` is UNIQUE: a browser's
//     PushManager endpoint identifies the subscription itself, so
//     re-subscribing the SAME endpoint (e.g. re-clicking the button) is an
//     upsert, not a duplicate row. `failure_count`/`last_error_at`/
//     `last_success_at` are maintained by the daily send job — a 404/410
//     from the push service means the subscription is gone and the row is
//     DELETED outright (not just flagged), per the issue's own instruction
//     ("otherwise dead endpoints accumulate forever").
//   - `push_notify_log`: the anti-spam ledger, ONE row per (user, reason).
//     `reason` is a fixed vocabulary (CHECK), not a free string, so a typo
//     in job code can never silently create an untracked reason. The job
//     DELETES a row the moment its condition clears (re-arm) and only
//     INSERTs/UPDATEs `last_notified_at` after an actual successful send —
//     see `jobs::notifications`.
const V23_PUSH_NOTIFICATIONS: &str = r#"
CREATE TABLE IF NOT EXISTS push_subscriptions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id         INTEGER NOT NULL REFERENCES users(id),
    endpoint        TEXT    NOT NULL UNIQUE,
    p256dh          TEXT    NOT NULL,
    auth            TEXT    NOT NULL,
    created_at      TEXT    NOT NULL DEFAULT (datetime('now')),
    last_success_at TEXT,
    last_error_at   TEXT,
    failure_count   INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_push_subscriptions_user ON push_subscriptions(user_id);

CREATE TABLE IF NOT EXISTS push_notify_log (
    user_id          INTEGER NOT NULL REFERENCES users(id),
    reason           TEXT    NOT NULL CHECK (reason IN ('low_credit', 'pass_expiring')),
    last_notified_at TEXT    NOT NULL,
    PRIMARY KEY (user_id, reason)
);
"#;

// V24 (#264 follow-up, owner decision 2026-08-08): the "max 2 notifications
// per episode, then silence until the condition clears" anti-spam rule
// needs a per-(user, reason) counter alongside `last_notified_at` — a
// plain additive `ALTER TABLE ADD COLUMN` with a constant DEFAULT, which
// SQLite supports natively (no rebuild dance — that pattern is only for
// adding/widening a CHECK constraint, not a new column). `push_notify_log`
// has no dependent view/trigger either way. Incremental rather than
// editing V23 directly: V23 already shipped on `dev` (`db-migrations.md` /
// `.claude/rules` convention treats a pushed migration as immutable, this
// being a production project).
const V24_PUSH_NOTIFY_LOG_SENT_COUNT: &str = r#"
ALTER TABLE push_notify_log ADD COLUMN sent_count INTEGER NOT NULL DEFAULT 0;
"#;

// V25 (#264 review finding): `db::push::last_topup_amount` runs a
// `WHERE user_id = ?` scan against `transactions` once per customer, every
// day (the daily notifications job) — with no index, that's a full-table
// scan per customer per day. `transactions` had NO index on `user_id` at
// all before this (a pre-existing gap the review surfaced while looking at
// this new query — several OTHER existing queries, e.g. `my_balance.rs`'s
// recent-transactions list and `routes/users.rs`'s `topped_up` aggregate,
// filter the same column and benefit equally). Plain additive index, no
// rebuild dance needed.
const V25_TRANSACTIONS_USER_ID_INDEX: &str = r#"
CREATE INDEX IF NOT EXISTS idx_transactions_user_id ON transactions(user_id);
"#;

// V26 (#328): `door.rs`'s same-day press count and `payments.rs`'s
// duplicate-visit `source` classification both used to key off free-text
// `note LIKE 'door:%'` — a convention `patch_note` never guards against, so
// a staff member editing ANY transaction's note to start with `door:`
// silently got counted as a door press. A dedicated boolean column is the
// single source of truth going forward; `note` stays a human-readable label
// only. Backfilled from the CURRENT `note LIKE 'door:%'` rows — this
// matches production data exactly (checked read-only before writing this
// migration: 225 matching rows out of 93166 total transactions on prod,
// 212 of them the literal `'door: 1st'`), since that convention has been
// accurate for every row written so far; only a FUTURE corrupting edit is
// what this closes off.
const V26_TRANSACTIONS_IS_DOOR_PRESS: &str = r#"
ALTER TABLE transactions ADD COLUMN is_door_press INTEGER NOT NULL DEFAULT 0;
UPDATE transactions SET is_door_press = 1 WHERE note LIKE 'door:%';
"#;

// V27 (#329): class-visit services (Fitness, Spinning) were identified
// everywhere by matching `name_en` string literals against the DB row,
// even though `services.kind` already exists and is the stable, admin-
// rename-proof handle for exactly this ("is this a class visit?" /
// "which service is Spinning specifically?") purpose — already used that
// way for Fitness (`kind='single_entry'`, V16). Spinning never got an
// equivalent: it still shares `kind='generic'` with unrelated sellable
// items (Refreshments, Supplements, Card activation fee) — confirmed on
// prod read-only before writing this migration (services id=1,
// kind='generic', name_sk='Spinning', name_en='Spinning').
//
// SQLite cannot widen a CHECK constraint in place, so we re-create the
// services table — same DROP-TABLE + CREATE-new + INSERT + RENAME pattern
// as V8/V11/V16/V21. `services` is referenced by V18's `user_active_pass`
// VIEW and V20's `enforce_active_pass_invariant` TRIGGER, so — per the
// GOTCHA both migrations document — this rebuild must DROP VIEW / DROP
// TRIGGER before the rebuild and re-run their exact CREATE statements
// after the RENAME, inside this same migration transaction, or the RENAME
// fails with "no such table: main.services" (SQLite reparses every
// dependent object's stored SQL at that step). Worked pattern:
// db::migrations::tests::v8_drop_rename_pattern_works_with_fk_child_rows.
//
// Re-creating services also drops and re-adds the partial unique index on
// kind='monthly_pass' (same reason V16 does: without it, a second
// monthly_pass row could slip in between this migration and the next
// index creation) — and ADDS two new ones, on 'single_entry' and
// 'group_class', hardening the uniqueness door.rs/charger.rs already
// silently assume (review finding: nothing DB-level backed that before).
//
// `group_class` is a NEW, DISTINCT kind value — NOT merged into
// `single_entry` — because `routes/door.rs`'s self-entry lookup
// (`WHERE kind = 'single_entry' ... LIMIT 1`) and `jobs/charger.rs`'s
// Spinning-price lookup (`fetch_one`) each need to resolve exactly ONE row
// by kind alone; sharing a value would make both queries ambiguous between
// the two rows. See `spinbike_core::services` for the resulting
// `FITNESS_KIND`/`SPINNING_KIND`/`CLASS_VISIT_KINDS` constants.
const V27_SPINNING_GROUP_CLASS_KIND: &str = r#"
-- 1. Drop the view + trigger that reference `services`, per the V16/V18/V20
--    rebuild GOTCHA. The view is always present by the time V27 runs (V18
--    always precedes it), but IF EXISTS on both reads more consistently
--    defensive than guarding only the trigger.
DROP VIEW IF EXISTS user_active_pass;
DROP TRIGGER IF EXISTS enforce_active_pass_invariant;

-- 2. Widen services.kind CHECK to include 'group_class'.
CREATE TABLE services_new (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          TEXT    NOT NULL DEFAULT 'generic'
                  CHECK (kind IN ('generic', 'monthly_pass', 'single_entry', 'group_class')),
    name_sk       TEXT    NOT NULL,
    name_en       TEXT    NOT NULL,
    default_price REAL    NOT NULL,
    active        INTEGER NOT NULL DEFAULT 1
);

INSERT INTO services_new (id, kind, name_sk, name_en, default_price, active)
SELECT id, kind, name_sk, name_en, default_price, active
  FROM services;

DROP TABLE services;
ALTER TABLE services_new RENAME TO services;

-- 3. Re-create partial unique index on kind='monthly_pass', and ADD the
--    equivalent for 'single_entry' and 'group_class' — a review finding on
--    this migration: door.rs's self-entry lookup and charger.rs's
--    Spinning-price lookup each resolve ONE row by kind alone with no
--    DB-level guarantee backing that assumption (the only thing preventing
--    a second row is routes/admin.rs::create_service's allow-list, which
--    only rejects kind at creation time — this index makes the invariant
--    unconditional). 'single_entry' has been live since V16 with no index;
--    backfilling it here is safe (exactly one existing row, Fitness).
--    'group_class' has zero rows at this point (the retag is step 5,
--    below), so creating its index here is also a no-op until then.
CREATE UNIQUE INDEX idx_services_monthly_pass
    ON services(kind) WHERE kind = 'monthly_pass';
CREATE UNIQUE INDEX idx_services_single_entry
    ON services(kind) WHERE kind = 'single_entry';
CREATE UNIQUE INDEX idx_services_group_class
    ON services(kind) WHERE kind = 'group_class';

-- 4. Re-create the view + trigger dropped in step 1, unchanged.
CREATE VIEW IF NOT EXISTS user_active_pass AS
SELECT user_id, pass_tx_id, valid_until
FROM (
    SELECT t.user_id     AS user_id,
           t.id          AS pass_tx_id,
           t.valid_until AS valid_until,
           ROW_NUMBER() OVER (
               PARTITION BY t.user_id
               ORDER BY t.valid_until DESC, t.id DESC
           ) AS rn
    FROM transactions t
    WHERE t.action = 'charge'
      AND t.service_id = (SELECT id FROM services WHERE kind = 'monthly_pass')
      AND t.valid_until IS NOT NULL
      AND t.deleted_at IS NULL
)
WHERE rn = 1;

CREATE TRIGGER IF NOT EXISTS enforce_active_pass_invariant
BEFORE INSERT ON transactions
WHEN NEW.valid_until IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'valid_until requires action=charge and a monthly_pass service')
    WHERE NEW.action != 'charge'
       OR NOT EXISTS (
            SELECT 1 FROM services
            WHERE id = NEW.service_id AND kind = 'monthly_pass'
       );
END;

-- 5. Re-tag the seeded Spinning row so every class-visit identification
--    site can look it up by kind alone (name is i18n-mutable; kind is the
--    stable handle) — same treatment V16 gave Fitness.
UPDATE services
   SET kind = 'group_class'
 WHERE name_sk = 'Spinning';
"#;

// V28: per-user opt-in flag for the daily contiguous monthly-pass
// auto-renewal (#374). Replaces the removed visit-triggered mechanism
// (#365/#372). Default 0 (OFF) for everyone; staff toggles it per customer.
// The daily `jobs::pass_renewal` job renews ONLY users with this flag set
// whose latest (non-voided) pass has expired. Additive column with a NOT NULL
// DEFAULT — safe on the live prod DB (no backfill, no existing data touched),
// same shape as V16's `allow_self_entry`.
const V28_USERS_AUTO_RENEW_PASS: &str = r#"
ALTER TABLE users ADD COLUMN auto_renew_pass INTEGER NOT NULL DEFAULT 0;
"#;

// V29: remove the dead `center_name` settings row (#380). Seeded by V1
// ("Squash Centrum Smizany") but never read by any production code — the
// generic admin Settings tab lists every `settings` row, so the stale value
// showed up there as if it configured something. `bike_count` stays (still
// read by `get_bike_count`). Pure row DELETE, no schema change; a no-op on a
// DB where the row is already gone.
const V29_DROP_CENTER_NAME_SETTING: &str = r#"
DELETE FROM settings WHERE key = 'center_name';
"#;

// V30: instructor cleanup + Tue/Thu start time (#381, owner ROZHODNUTE
// 2026-10-12, including the PERMANENT deletion of the extra instructors).
//
// Prod before this migration (read 2026-10-12): instructors 1 Stevo,
// 2 Vlada, 3 Stopa, 4 Mesacna, 5 Kredit, 6 Hotovost, 7 Marosh (inactive),
// 8 Vlada-with-accent — legacy/duplicate rows; class_templates 1 Mon / 3 Wed
// -> instructor 1, 2 Tue / 4 Thu -> instructor 2, all at 18:00 (V6 seed).
//
// 1. id 1 is the instructor the owner calls "Stopa" (Mon/Wed) -> rename.
//    id 2 "Vlada" (Tue/Thu) is kept as is.
// 2. Delete every instructor NO class_template references (active or not):
//    on prod exactly ids 3-8; on a fresh DB nothing (V6 only seeds 1 + 2,
//    both referenced). Referenced rows are never touched, so the
//    `class_templates.instructor_id` FK can never be violated.
// 3. Tue/Thu (templates 2 + 4, matched by id as decided on the ticket, with
//    the weekday as a guard so a DB whose ids differ is left alone and the
//    post-condition below fails loudly instead) move to 18:30. Bookings key
//    on (template_id, date), so existing bookings stay valid.
const V30_INSTRUCTORS_CLEANUP_TUE_THU_1830: &str = r#"
UPDATE instructors SET name = 'Stopa' WHERE id = 1;

DELETE FROM instructors
 WHERE id NOT IN (SELECT instructor_id FROM class_templates WHERE instructor_id IS NOT NULL);

UPDATE class_templates SET start_time = '18:30'
 WHERE (id = 2 AND weekday = 1) OR (id = 4 AND weekday = 3);
"#;

// V31: spinning recurring bookings / reminder / binding charge (#382).
// Purely additive nullable columns on `bookings` — no backfill, no existing
// row touched (prod 2026-10-12: 9 bookings, all charged, none cancelled):
//
// - `reminded_at`: when the 18:00 day-before reminder was successfully sent
//   for THIS booking (push, or the e-mail fallback). The reminder job's
//   per-booking dedupe — stamped only after a successful send, so a startup
//   tick or a second run never double-sends (the per-(user, reason)
//   `push_notify_log` cooldown is deliberately NOT reused, it would suppress
//   the next week's reminder).
// - `cancelled_by` / `cancel_kind`: who cancelled and in which capacity.
//   'customer' = the customer themselves (before the 09:00 deadline),
//   'staff' = staff/admin (any time, refund when charged), 'unsubscribe' =
//   the system ending a recurring subscription. The materialiser never
//   re-creates a (user, template, date) that has a 'customer'/'staff' (or
//   legacy NULL-kind) cancellation, but may re-create one an earlier
//   unsubscribe cancelled when the customer subscribes again.
// - `refund_transaction_id`: the separate `transactions` row that reversed
//   this booking's charge when staff cancelled it after it was charged —
//   the linkage is by id, never by note text.
const V31_BOOKINGS_REMINDER_CANCEL_REFUND: &str = r#"
ALTER TABLE bookings ADD COLUMN reminded_at TEXT;
ALTER TABLE bookings ADD COLUMN cancelled_by INTEGER REFERENCES users(id);
ALTER TABLE bookings ADD COLUMN cancel_kind TEXT
    CHECK (cancel_kind IS NULL OR cancel_kind IN ('customer', 'staff', 'unsubscribe'));
ALTER TABLE bookings ADD COLUMN refund_transaction_id INTEGER REFERENCES transactions(id);
"#;

// V32: guests on a spinning booking (#389, owner ROZHODNUTÉ 2026-10-25 —
// "Approach A": a guest is a COUNT on the host's own booking, no name, no
// account). Purely additive — every existing booking gets `guests = 0`.
//
// - `bookings.guests`: extra seats the host brings (0..=4, CHECK-enforced
//   as a backstop for `spinbike_core::booking::MAX_GUESTS`). Capacity is
//   counted in SEATS = SUM(1 + guests) over the active bookings.
// - `booking_guest_charges`: one row per CHARGED guest seat, linking the
//   booking to the host's `visit` ledger row the 09:00 charger (or a staff
//   increase after the charge) wrote for that seat. `released_at` marks a
//   seat given back (staff reduced the guests or cancelled the booking);
//   `refund_transaction_id` is the separate `storno` row when that release
//   refunded a non-voided, negative charge. The link is by id — never by
//   note text (same rule as `bookings.refund_transaction_id`, V31).
const V32_BOOKING_GUESTS: &str = r#"
ALTER TABLE bookings ADD COLUMN guests INTEGER NOT NULL DEFAULT 0
    CHECK (guests BETWEEN 0 AND 4);

CREATE TABLE booking_guest_charges (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    booking_id            INTEGER NOT NULL REFERENCES bookings(id),
    transaction_id        INTEGER NOT NULL REFERENCES transactions(id),
    released_at           TEXT,
    refund_transaction_id INTEGER REFERENCES transactions(id),
    created_at            TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_booking_guest_charges_booking ON booking_guest_charges(booking_id);
"#;

// V33: staff ack of a seat the CUSTOMER freed (#391, owner ROZHODNUTÉ
// 2026-11-28 — the Desk's "Odhlasili sa zo spinningu" block). Purely
// additive, both columns NULL for every existing row.
//
// - `freed_seen_at`: when a staff member clicked "Videne" on the Desk row of
//   this cancelled booking (server-side, so the ack syncs across devices).
// - `freed_seen_by`: who clicked it.
//
// The "customer-freed" rule itself lives in `db::freed_seats`, not here.
const V33_BOOKINGS_FREED_SEEN: &str = r#"
ALTER TABLE bookings ADD COLUMN freed_seen_at TEXT;
ALTER TABLE bookings ADD COLUMN freed_seen_by INTEGER REFERENCES users(id);
"#;

#[cfg(test)]
mod tests {
    use super::MIGRATIONS;
    use crate::db::{create_memory_pool, run_migrations};
    use sqlx::Connection;

    #[tokio::test]
    async fn v4_adds_valid_until_column() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // PRAGMA table_info(transactions) returns one row per column with name/type.
        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('transactions')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        assert!(
            names.contains(&"valid_until"),
            "transactions.valid_until column missing; found columns: {names:?}"
        );
    }

    #[tokio::test]
    async fn v4_seeds_monthly_pass_service() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // V4 seeded the pass; V8 dual-language schema renamed the column to
        // name_en/name_sk and tagged the row with kind='monthly_pass'.
        let (name_en, price, active): (String, f64, i64) = sqlx::query_as(
            "SELECT name_en, default_price, active FROM services WHERE kind = 'monthly_pass'",
        )
        .fetch_one(&pool)
        .await
        .expect("Monthly pass service must be seeded by V4");
        assert_eq!(name_en, "Monthly pass");
        assert_eq!(price, 35.0);
        assert_eq!(active, 1);
    }

    #[tokio::test]
    async fn v4_is_idempotent() {
        // Running migrations twice must not fail (second run should be no-op).
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 1, "Monthly pass must be seeded exactly once");
    }

    /// V18 `user_active_pass` view is the canonical active-pass definition:
    /// per user, the latest NON-VOIDED monthly_pass charge (id + expiry).
    /// A voided pass, a non-pass service charge carrying a valid_until, and a
    /// row with no valid_until must all be excluded.
    #[tokio::test]
    async fn v18_user_active_pass_view_is_canonical() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // This test asserts the VIEW's own `service_id = monthly_pass` filter by
        // seeding a deliberately-invalid row (a Spinning charge carrying a
        // valid_until) and proving the view excludes it. The V20 trigger (#204)
        // now makes such a row impossible to INSERT — which is the point — so we
        // drop it for this test's setup to keep exercising the view's predicate
        // directly. The trigger itself is proven in v20_enforces_active_pass_invariant.
        sqlx::query("DROP TRIGGER IF EXISTS enforce_active_pass_invariant")
            .execute(&pool)
            .await
            .unwrap();

        let pass_svc: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let spin_svc: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE name_en = 'Spinning'")
                .fetch_one(&pool)
                .await
                .unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name) VALUES ('v18@x','v18') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // A non-pass (Spinning) charge that happens to carry a valid_until must
        // NOT be treated as a monthly pass.
        sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -5.0, 'charge', date('now','+90 days'))",
        )
        .bind(uid)
        .bind(spin_svc)
        .execute(&pool)
        .await
        .unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_active_pass WHERE user_id = ?")
            .bind(uid)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 0, "a non-monthly_pass charge must not count as a pass");

        // Two real monthly-pass charges — the view exposes the LATEST one.
        let older: i64 = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -35.0, 'charge', date('now','+10 days')) RETURNING id",
        )
        .bind(uid)
        .bind(pass_svc)
        .fetch_one(&pool)
        .await
        .unwrap();
        let newer: i64 = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -35.0, 'charge', date('now','+40 days')) RETURNING id",
        )
        .bind(uid)
        .bind(pass_svc)
        .fetch_one(&pool)
        .await
        .unwrap();
        let tx_id: i64 =
            sqlx::query_scalar("SELECT pass_tx_id FROM user_active_pass WHERE user_id = ?")
                .bind(uid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            tx_id, newer,
            "view must expose the latest pass by valid_until"
        );
        assert_ne!(tx_id, older);

        // Voiding the newer pass falls back to the older one...
        sqlx::query("UPDATE transactions SET deleted_at = datetime('now') WHERE id = ?")
            .bind(newer)
            .execute(&pool)
            .await
            .unwrap();
        let tx_id: i64 =
            sqlx::query_scalar("SELECT pass_tx_id FROM user_active_pass WHERE user_id = ?")
                .bind(uid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(tx_id, older, "a voided pass must be excluded");

        // ...and voiding both leaves the user with no active pass.
        sqlx::query("UPDATE transactions SET deleted_at = datetime('now') WHERE id = ?")
            .bind(older)
            .execute(&pool)
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_active_pass WHERE user_id = ?")
            .bind(uid)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 0, "all passes voided => no active pass");
    }

    /// V20 (#204): the active-pass invariant is enforced at the schema level by
    /// a BEFORE INSERT trigger — `valid_until IS NOT NULL` requires
    /// `action='charge'` AND a `service_id` whose service is `kind='monthly_pass'`.
    /// This is the core regression guard proving the constraint is real, not
    /// decorative: every violating INSERT shape must be REJECTED, and the one
    /// legitimate pass shape (plus any row that leaves valid_until NULL) must
    /// still be ACCEPTED.
    #[tokio::test]
    async fn v20_enforces_active_pass_invariant() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v20@x','V20','customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let pass_svc: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let spin_svc: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE name_en = 'Spinning'")
                .fetch_one(&pool)
                .await
                .unwrap();

        // (1) valid_until with a non-'charge' action -> REJECTED.
        let bad_action = sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, 0.0, 'visit', '2099-12-31')",
        )
        .bind(uid)
        .bind(pass_svc)
        .execute(&pool)
        .await;
        assert!(
            bad_action.is_err(),
            "valid_until with action != 'charge' must be rejected by the trigger"
        );

        // (2) valid_until on a non-monthly_pass service (Spinning) -> REJECTED.
        let bad_service = sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -5.0, 'charge', '2099-12-31')",
        )
        .bind(uid)
        .bind(spin_svc)
        .execute(&pool)
        .await;
        assert!(
            bad_service.is_err(),
            "valid_until on a non-monthly_pass service must be rejected by the trigger"
        );

        // (3) valid_until with a NULL service_id -> REJECTED (no monthly_pass match).
        let bad_null_service = sqlx::query(
            "INSERT INTO transactions (user_id, amount, action, valid_until)
             VALUES (?, -5.0, 'charge', '2099-12-31')",
        )
        .bind(uid)
        .execute(&pool)
        .await;
        assert!(
            bad_null_service.is_err(),
            "valid_until with a NULL service_id must be rejected by the trigger"
        );

        // (4) the one legitimate pass shape (charge + monthly_pass + valid_until) -> ACCEPTED.
        let good_pass = sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -35.0, 'charge', '2099-12-31')",
        )
        .bind(uid)
        .bind(pass_svc)
        .execute(&pool)
        .await;
        assert!(
            good_pass.is_ok(),
            "a valid monthly-pass charge with valid_until must be accepted"
        );

        // (5) an ordinary non-pass row (valid_until NULL) -> ACCEPTED (trigger does not fire).
        let normal_spin_charge = sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action)
             VALUES (?, ?, -5.0, 'charge')",
        )
        .bind(uid)
        .bind(spin_svc)
        .execute(&pool)
        .await;
        assert!(
            normal_spin_charge.is_ok(),
            "a non-pass row leaving valid_until NULL must be unaffected by the trigger"
        );
    }

    #[tokio::test]
    async fn v5_adds_booking_columns_and_persistent_table() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // After V5+V13: bookings retains source, charged_at, charge_transaction_id
        // but card_id is removed by V13. Check the surviving columns.
        let cols: Vec<(String,)> = sqlx::query_as("SELECT name FROM pragma_table_info('bookings')")
            .fetch_all(&pool)
            .await
            .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        for c in ["source", "charged_at", "charge_transaction_id"] {
            assert!(names.contains(&c), "bookings missing column {c}");
        }
        // V13 drops card_id from bookings.
        assert!(
            !names.contains(&"card_id"),
            "bookings.card_id must be removed by V13; found: {names:?}"
        );

        // persistent_bookings exists with the right unique index (user_id keyed after V13).
        let tbl: Option<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='persistent_bookings'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(tbl.is_some(), "persistent_bookings table missing");

        let idx: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='persistent_bookings'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(
            idx.iter().any(|(n,)| n.contains("user_id_template_id")),
            "unique index on (user_id,template_id) missing; found: {idx:?}"
        );
    }

    #[tokio::test]
    async fn v5_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();
    }

    #[tokio::test]
    async fn v6_seeds_instructors_and_templates() {
        // V6's OWN seed, checked right after V6 — V30 (#381) later renames
        // instructor 1 and moves Tue/Thu to 18:30 by design, so the full
        // migration chain no longer ends in V6's shape.
        let pool = pool_migrated_to(6).await;

        let stevo_id: Option<i64> =
            sqlx::query_scalar("SELECT id FROM instructors WHERE name='Stevo' AND active=1")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert!(stevo_id.is_some(), "Stevo must be seeded");

        let vlada_id: Option<i64> =
            sqlx::query_scalar("SELECT id FROM instructors WHERE name='Vlada' AND active=1")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert!(vlada_id.is_some(), "Vlada must be seeded");

        // Exactly 4 templates at 18:00 with capacity 19, one per weekday 0..=3.
        let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(
            "SELECT weekday, start_time, capacity, instructor_id
             FROM class_templates
             WHERE start_time = '18:00' AND active = 1
             ORDER BY weekday",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        assert_eq!(rows.len(), 4, "expected 4 seeded templates");
        for (i, (wd, st, cap, inst)) in rows.iter().enumerate() {
            assert_eq!(*wd, i as i64);
            assert_eq!(st, "18:00");
            assert_eq!(*cap, 19);
            let expected = if *wd == 0 || *wd == 2 {
                stevo_id.unwrap()
            } else {
                vlada_id.unwrap()
            };
            assert_eq!(*inst, expected, "wrong instructor for weekday {wd}");
        }
    }

    #[tokio::test]
    async fn v6_is_idempotent_and_does_not_duplicate() {
        // Re-run V6's own SQL on a DB that already went through V6: its
        // `WHERE NOT EXISTS` guards must keep it from duplicating rows.
        // (Checked at V6, not after the full chain — V30 (#381) renames
        // instructor 1 and moves Tue/Thu to 18:30 on purpose.)
        let pool = pool_migrated_to(6).await;
        let v6_sql = MIGRATIONS.iter().find(|(v, _, _)| *v == 6).unwrap().2;
        sqlx::raw_sql(v6_sql).execute(&pool).await.unwrap();

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM class_templates WHERE start_time='18:00' AND active=1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count, 4);

        let instr_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM instructors WHERE name IN ('Stevo','Vlada')")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(instr_count, 2);
    }

    #[tokio::test]
    async fn v7_adds_deleted_at_to_transactions() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('transactions')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let names: Vec<_> = cols.into_iter().map(|(n,)| n).collect();
        assert!(
            names.iter().any(|n| n == "deleted_at"),
            "transactions should have deleted_at column after V7 migrations, got {names:?}"
        );
    }

    #[tokio::test]
    async fn v7_migration_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap(); // second run must not error
    }

    #[tokio::test]
    async fn v8_services_have_dual_lang_and_kind() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Schema: name_sk, name_en, kind, default_price, active (no `name`).
        let cols: Vec<(String,)> = sqlx::query_as("SELECT name FROM pragma_table_info('services')")
            .fetch_all(&pool)
            .await
            .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        for col in [
            "id",
            "kind",
            "name_sk",
            "name_en",
            "default_price",
            "active",
        ] {
            assert!(
                names.contains(&col),
                "missing column {col} in services, got {names:?}"
            );
        }
        assert!(
            !names.contains(&"name"),
            "old `name` column must be dropped"
        );

        // Existing rows preserved with correct dual-lang
        let rows: Vec<(i64, String, String, String)> =
            sqlx::query_as("SELECT id, kind, name_sk, name_en FROM services ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        let by_kind: std::collections::HashMap<&str, &(i64, String, String, String)> =
            rows.iter().map(|r| (r.1.as_str(), r)).collect();
        let pass = by_kind
            .get("monthly_pass")
            .expect("monthly_pass row missing");
        // V14 renames this label; see `v14_renames_monthly_pass_label`.
        assert_eq!(pass.2, "Mesačná permanentka");
        assert_eq!(pass.3, "Monthly pass");

        // Three new generic rows seeded
        for n_sk in ["Občerstvenie", "Doplnky výživy", "Aktivácia karty"] {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name_sk = ?")
                .bind(n_sk)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 1, "service '{n_sk}' should be seeded once");
        }
    }

    #[tokio::test]
    async fn v8_only_one_monthly_pass_allowed() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let res = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('monthly_pass', 'Druhý preplatok', 'Second pass', 35.0)",
        )
        .execute(&pool)
        .await;
        assert!(
            res.is_err(),
            "partial unique index on kind='monthly_pass' must reject duplicates"
        );
    }

    #[tokio::test]
    async fn v8_kind_check_constraint_rejects_unknown() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let res = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('foobar', 'X', 'Y', 1.0)",
        )
        .execute(&pool)
        .await;
        assert!(res.is_err(), "kind CHECK constraint must reject 'foobar'");
    }

    #[tokio::test]
    async fn v8_is_idempotent() {
        // Running migrations twice must not fail. Idempotency is enforced by
        // the schema_version check in run_migrations, but exercise it.
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();

        for n_sk in ["Občerstvenie", "Doplnky výživy", "Aktivácia karty"] {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name_sk = ?")
                .bind(n_sk)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 1, "service '{n_sk}' must be seeded exactly once");
        }
    }

    #[tokio::test]
    async fn v8_drop_rename_pattern_works_with_fk_child_rows() {
        // Production scenario: services has child rows in transactions referencing
        // services(id). The CREATE/INSERT/DROP/RENAME pattern only works when FK
        // enforcement is OFF for the duration of the migration — the migration
        // runner toggles `PRAGMA foreign_keys` before/after the transaction so
        // V8 succeeds against a populated transactions table.
        //
        // (`PRAGMA defer_foreign_keys = TRUE` inside an open transaction does
        // NOT work for this pattern: SQLite registers the FK violation when
        // DROP TABLE implicitly DELETEs the parent rows, and the subsequent
        // RENAME of the new table to the old name does not clear the pending
        // violation. PRAGMA foreign_keys = OFF (per-connection, before BEGIN)
        // is the only mechanism that works.)
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Seed a transaction with a real services(id) FK ref.
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('fk-test@x', 'FK Test', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let svc_id: i64 = sqlx::query_scalar("SELECT id FROM services WHERE kind='monthly_pass'")
            .fetch_one(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, created_at)
             VALUES (?, ?, -35.0, 'debit', '2026-01-01 12:00:00')",
        )
        .bind(user_id)
        .bind(svc_id)
        .execute(&pool)
        .await
        .unwrap();

        // Acquire a single connection so PRAGMA + BEGIN target the same one.
        // Mirror what run_migrations does for every migration.
        let mut conn = pool.acquire().await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&mut *conn)
            .await
            .unwrap();
        let mut tx = conn.begin().await.unwrap();

        // V18's `user_active_pass` VIEW *and* V20's `enforce_active_pass_invariant`
        // TRIGGER both reference `services`. SQLite reparses every dependent
        // object's stored SQL during ALTER TABLE ... RENAME, so a DROP+RENAME
        // rebuild of `services` fails once either exists ("no such table:
        // main.services") unless BOTH are dropped first and recreated after. Any
        // FUTURE real migration that needs this same rebuild pattern on `services`
        // (or `transactions`, which the view AND the trigger also reference) MUST
        // do the same — this test simulates that requirement.
        sqlx::query("DROP VIEW user_active_pass")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("DROP TRIGGER IF EXISTS enforce_active_pass_invariant")
            .execute(&mut *tx)
            .await
            .unwrap();

        sqlx::query(
            "CREATE TABLE services_test_rebuild (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL DEFAULT 'generic',
                name_sk TEXT NOT NULL,
                name_en TEXT NOT NULL,
                default_price REAL NOT NULL,
                active INTEGER NOT NULL DEFAULT 1
            )",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO services_test_rebuild
                SELECT id, kind, name_sk, name_en, default_price, active FROM services",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("DROP TABLE services")
            .execute(&mut *tx)
            .await
            .expect("DROP TABLE services must succeed with foreign_keys = OFF");
        sqlx::query("ALTER TABLE services_test_rebuild RENAME TO services")
            .execute(&mut *tx)
            .await
            .unwrap();
        // Recreate the view AND trigger dropped above, mirroring how a real
        // future migration must re-attach both after rebuilding `services`.
        sqlx::raw_sql(super::V18_USER_ACTIVE_PASS_VIEW)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::raw_sql(super::V20_ACTIVE_PASS_INVARIANT_TRIGGER)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit()
            .await
            .expect("commit must succeed — preserved ids restore FK validity");
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&mut *conn)
            .await
            .unwrap();
        // Release the only connection back to the pool so the validity probe
        // below can acquire it.
        drop(conn);

        // The transaction's service_id ref still resolves after rebuild.
        let still_valid: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM transactions t
                JOIN services s ON s.id = t.service_id
                WHERE t.user_id = ?
            )",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            still_valid,
            "transactions.service_id ref must still resolve after table rebuild"
        );
    }

    #[tokio::test]
    async fn v9_transactions_have_legacy_backfilled_column() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // PRAGMA table_info returns: cid, name, type, notnull, dflt_value, pk
        let cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
            sqlx::query_as("PRAGMA table_info(transactions)")
                .fetch_all(&pool)
                .await
                .unwrap();
        let lb = cols
            .iter()
            .find(|c| c.1 == "legacy_backfilled")
            .expect("legacy_backfilled column missing on transactions");
        assert_eq!(lb.2.to_uppercase(), "INTEGER");
        assert_eq!(lb.3, 1, "legacy_backfilled must be NOT NULL");
    }

    #[tokio::test]
    async fn v10_adds_note_column_to_transactions() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('transactions')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        assert!(
            names.contains(&"note"),
            "transactions.note column missing; found: {names:?}"
        );
    }

    #[tokio::test]
    async fn v10_note_defaults_to_null_for_existing_rows() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // Inserting a row without a note column read should yield NULL.
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('note-test@x', 'Note Test', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO transactions (user_id, amount, action) VALUES (?, ?, ?)")
            .bind(user_id)
            .bind(1.0_f64)
            .bind("topup")
            .execute(&pool)
            .await
            .unwrap();
        let note: Option<String> =
            sqlx::query_scalar("SELECT note FROM transactions WHERE user_id = ?")
                .bind(user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(note.is_none(), "fresh row's note must be NULL");
    }

    // V11 — note CHECK constraint -------------------------------------

    #[tokio::test]
    async fn v11_note_check_accepts_200_chars() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Seed a user so the transactions.user_id FK is satisfied (per V8/V10
        // test convention). Migrations re-enable foreign_keys at the end.
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v11-ok-200@x', 'V11 OK 200', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // Insert a transaction with a 200-char note (exactly at the bound).
        // Use a Slovak diacritic so the byte count > 200 but char count = 200,
        // matching the server-side validator (uses chars().count(), not len()).
        let note: String = "á".repeat(200);
        sqlx::query(
            "INSERT INTO transactions (user_id, amount, action, note)
             VALUES (?, ?, 'charge', ?)",
        )
        .bind(user_id)
        .bind(5.0_f64)
        .bind(&note)
        .execute(&pool)
        .await
        .expect("200-char note must be accepted");
    }

    #[tokio::test]
    async fn v11_note_check_rejects_201_chars() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v11-reject-201@x', 'V11 Reject 201', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let note: String = "á".repeat(201);
        let res = sqlx::query(
            "INSERT INTO transactions (user_id, amount, action, note)
             VALUES (?, ?, 'charge', ?)",
        )
        .bind(user_id)
        .bind(5.0_f64)
        .bind(&note)
        .execute(&pool)
        .await;

        let err = res.expect_err("201-char note must be rejected");
        let msg = err.to_string();
        // Match the SQLite CHECK violation specifically — a generic "FOREIGN
        // KEY constraint failed" must NOT pass this test (that would mean we
        // failed for the wrong reason).
        assert!(
            msg.contains("CHECK"),
            "expected CHECK constraint violation, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v11_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // Second run must not error — schema_version check should make V11
        // a no-op on the already-migrated DB.
        run_migrations(&pool).await.unwrap();
    }

    #[tokio::test]
    async fn v11_preserves_existing_rows_across_idempotent_rerun() {
        // Regression fence for the V11 CREATE_NEW + INSERT + DROP + RENAME
        // pattern: even though run_migrations runs the whole chain once and
        // V11 is then schema_version-gated to a no-op, exercise the property
        // that re-running migrations against a populated transactions table
        // does NOT lose rows. Catches a hypothetical future migration that
        // re-rebuilds transactions but forgets to copy data, AND verifies
        // the bookings.charge_transaction_id FK still resolves after a
        // populated re-run cycle.
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role)
             VALUES ('preserve@test.local', 'Preserver', 'customer')
             RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // Seed 5 transactions and 5 bookings, each booking pointing at a
        // different transaction.
        for i in 0..5 {
            let tx_id: i64 = sqlx::query_scalar(
                "INSERT INTO transactions (user_id, amount, action)
                 VALUES (?, ?, 'charge') RETURNING id",
            )
            .bind(user_id)
            .bind(1.0_f64 + i as f64)
            .fetch_one(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO bookings (template_id, date, user_id, charge_transaction_id)
                 VALUES (1, ?, ?, ?)",
            )
            .bind(format!("2026-12-{:02}", i + 1))
            .bind(user_id)
            .bind(tx_id)
            .execute(&pool)
            .await
            .unwrap();
        }

        // Re-run migrations; V11 should remain a no-op via schema_version.
        run_migrations(&pool).await.unwrap();

        let tx_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(tx_count, 5, "transactions row count must survive re-run");

        let bk_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bookings")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(bk_count, 5, "bookings row count must survive re-run");

        // FK-via-join must still resolve for all 5.
        let joined: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM transactions t
             JOIN bookings b ON b.charge_transaction_id = t.id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            joined, 5,
            "bookings.charge_transaction_id FK must resolve for all 5 rows"
        );
    }

    #[tokio::test]
    async fn v11_drop_rename_pattern_preserves_bookings_fk() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Seed: a transaction + a booking that references it via charge_transaction_id.
        // After V11 recreates `transactions`, the FK on bookings.charge_transaction_id
        // must continue to resolve (V8 precedent — FK reattaches by table name on RENAME).
        let tx_user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v11-fk-tx@x', 'V11 FK TX', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let tx_id: i64 = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, amount, action)
             VALUES (?, 5.0, 'charge') RETURNING id",
        )
        .bind(tx_user_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // bookings requires (template_id, date, user_id) NOT NULL FKs.
        // Migrations seed a class_template at id=1 (V6_SEED_SPIN_CLASSES).
        // users requires (email, name, role) — name is NOT NULL.
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, password_hash, role)
             VALUES ('booker@test.local', 'Test Booker', 'x', 'admin')
             RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO bookings (template_id, date, user_id, charge_transaction_id)
             VALUES (1, '2026-12-01', ?, ?)",
        )
        .bind(user_id)
        .bind(tx_id)
        .execute(&pool)
        .await
        .expect("booking insert must succeed with V11 in place");

        // Verify FK resolves: join must produce a row.
        let joined: i64 = sqlx::query_scalar(
            "SELECT t.id FROM transactions t
             JOIN bookings b ON b.charge_transaction_id = t.id
             WHERE b.charge_transaction_id IS NOT NULL
             LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .expect("transactions ↔ bookings FK must resolve after V11 rebuild");
        assert_eq!(joined, tx_id);
    }

    #[tokio::test]
    async fn v12_normalizes_every_legacy_pattern() {
        use crate::db::{create_memory_pool, run_migrations};
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // One seed pattern (id 1003: action='debit' with valid_until set) is a
        // legacy invariant-VIOLATING row — exactly the shape V12 exists to
        // normalize. In the real upgrade V12 ran BEFORE the V20 trigger (#204)
        // existed, so those legacy rows predate the trigger. This test force-
        // re-runs V12 in an environment where V20 is already applied, so we drop
        // the trigger to reproduce that pre-V20 world and seed the legacy row.
        // (The other seeds leave valid_until NULL, so the trigger never fires on
        // them anyway.) The trigger's own behaviour is proven in
        // v20_enforces_active_pass_invariant.
        sqlx::query("DROP TRIGGER IF EXISTS enforce_active_pass_invariant")
            .execute(&pool)
            .await
            .unwrap();

        // Seed one row of every pattern from the spec mutation table.
        // Insert raw legacy-shape rows post-migration, then force V12 to
        // re-run by clearing its schema_version entry.
        // Post-V13 transactions requires user_id NOT NULL — seed a user first.
        let v12_user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v12-norm@x', 'V12 Norm', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        // Each row needs user_id; use individual inserts to avoid repeated-bind complexity.
        for (id, action, amount, valid_until) in [
            (1001i64, "debit", 3.0f64, None::<String>),
            (1002, "debit", 0.0, None),
            (1003, "debit", 0.0, Some("2026-12-31".to_string())),
            (1004, "credit", 2.0, None),
            (1005, "credit", 0.0, None),
            (1006, "credit", -30.0, None),
            (1007, "activation", 30.0, None),
            (1008, "storno", 2.5, None),
            (1009, "storno", 0.0, None),
            // New-convention rows: V12 must leave these unchanged.
            (1010, "charge", -5.0, None),
            (1011, "topup", 7.5, None),
            (1012, "visit", 0.0, None),
        ] {
            sqlx::query(
                "INSERT INTO transactions (id, user_id, action, amount, valid_until)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(v12_user_id)
            .bind(action)
            .bind(amount)
            .bind(valid_until)
            .execute(&pool)
            .await
            .unwrap();
        }

        // Force V12 to re-run by executing the SQL directly. (run_migrations
        // tracks applied migrations by MAX(version); after V13 is applied,
        // simply deleting V12's schema_version row no longer triggers a re-run.)
        let v12_sql = MIGRATIONS.iter().find(|(v, _, _)| *v == 12).unwrap().2;
        for stmt in v12_sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(stmt).execute(&pool).await.unwrap();
        }

        let rows: Vec<(i64, String, f64)> = sqlx::query_as(
            "SELECT id, action, amount FROM transactions
             WHERE id BETWEEN 1001 AND 1012
             ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        let expected: Vec<(i64, &str, f64)> = vec![
            (1001, "charge", -3.0),  // debit > 0 → charge, negated
            (1002, "visit", 0.0),    // debit = 0, no valid_until → visit
            (1003, "charge", 0.0),   // debit = 0, valid_until set → charge
            (1004, "topup", 2.0),    // credit > 0 → topup
            (1005, "topup", 0.0),    // credit = 0 → topup
            (1006, "charge", -30.0), // credit < 0 → charge (already negative)
            (1007, "topup", 30.0),   // activation → topup
            (1008, "storno", 2.5),   // storno > 0 → unchanged (void semantic)
            (1009, "storno", 0.0),   // storno = 0 → unchanged
            (1010, "charge", -5.0),  // already-new charge → unchanged
            (1011, "topup", 7.5),    // already-new topup → unchanged
            (1012, "visit", 0.0),    // already-new visit → unchanged
        ];

        assert_eq!(rows.len(), expected.len(), "all 12 rows must survive");
        for ((id, action, amount), (eid, eaction, eamount)) in rows.iter().zip(expected.iter()) {
            assert_eq!(id, eid, "row id mismatch");
            assert_eq!(action, eaction, "row {id}: action mismatch");
            assert!(
                (amount - eamount).abs() < 1e-9,
                "row {id}: amount {amount} != {eamount}"
            );
        }
    }

    #[tokio::test]
    async fn v12_is_idempotent() {
        use crate::db::{create_memory_pool, run_migrations};
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Post-V13 transactions requires user_id NOT NULL — seed a user first.
        let v12i_user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v12-idem@x', 'V12 Idem', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO transactions (id, user_id, action, amount) VALUES
               (2001, ?, 'debit',  3.0),
               (2002, ?, 'credit', 5.0)",
        )
        .bind(v12i_user_id)
        .bind(v12i_user_id)
        .execute(&pool)
        .await
        .unwrap();

        // First run: mutate. Execute V12 SQL directly (see comment in
        // v12_normalizes_every_legacy_pattern).
        let v12_sql = MIGRATIONS.iter().find(|(v, _, _)| *v == 12).unwrap().2;
        for stmt in v12_sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(stmt).execute(&pool).await.unwrap();
        }

        let after_first: Vec<(i64, String, f64)> = sqlx::query_as(
            "SELECT id, action, amount FROM transactions
             WHERE id IN (2001, 2002) ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        // Second run: no-op (no rows match the legacy guards anymore).
        for stmt in v12_sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(stmt).execute(&pool).await.unwrap();
        }

        let after_second: Vec<(i64, String, f64)> = sqlx::query_as(
            "SELECT id, action, amount FROM transactions
             WHERE id IN (2001, 2002) ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        assert_eq!(
            after_first, after_second,
            "second V12 run must leave rows unchanged (idempotency)"
        );
        // Sanity: state is the post-backfill shape.
        assert_eq!(after_first[0].1, "charge");
        assert!((after_first[0].2 - (-3.0)).abs() < 1e-9);
        assert_eq!(after_first[1].1, "topup");
        assert!((after_first[1].2 - 5.0).abs() < 1e-9);
    }

    // V13 — users replace cards ----------------------------------------

    /// Helper: execute a multi-statement SQL block the same way run_migrations
    /// does (split on ';', skip blanks, run each statement individually).
    /// Also toggles PRAGMA foreign_keys OFF/ON around the transaction so that
    /// DROP TABLE on a parent table with FK children succeeds.
    async fn apply_sql_block(pool: &sqlx::SqlitePool, sql: &str) {
        // Strip `-- line comments` before splitting on `;` — V14's comment text
        // contains semicolons (`(V8 seeds the old label; V14 renames it; ...)`),
        // and the naive splitter would otherwise treat those as statements.
        let stripped: String = sql
            .lines()
            .map(|line| match line.find("--") {
                Some(idx) => &line[..idx],
                None => line,
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut conn = pool.acquire().await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&mut *conn)
            .await
            .unwrap();
        let mut tx = conn.begin().await.unwrap();
        for stmt in stripped.split(';') {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            sqlx::query(trimmed)
                .execute(&mut *tx)
                .await
                .unwrap_or_else(|e| panic!("SQL statement failed: {e}\n  stmt: {trimmed}"));
        }
        tx.commit().await.unwrap();
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&mut *conn)
            .await
            .unwrap();
    }

    /// Build a fresh in-memory pool with `schema_version` bootstrapped and
    /// migrations `1..=max_version` applied by hand — the exact "run the SQL
    /// via `sqlx::raw_sql` inside a transaction, insert a schema_version
    /// row, toggle `PRAGMA foreign_keys` around the transaction" sequence
    /// `db::run_migrations` itself uses (see db/mod.rs) — WITHOUT going
    /// through the real `run_migrations`, which would apply every migration
    /// currently in `MIGRATIONS`, not stop at `max_version`. This is how a
    /// test reaches "the on-disk shape an older binary would have left
    /// mid-upgrade" so it can then seed data and observe a genuine
    /// `run_migrations` call apply the REMAINING migrations for real.
    ///
    /// Extracted (#338) from 8 near-identical copies of this same ~15-line
    /// bootstrap that had accumulated across these "genuine partial-upgrade"
    /// tests. Standardizes every call site on `sqlx::raw_sql`-based
    /// statement splitting (not the `apply_sql_block` helper above): 4 of
    /// the 8 originals used `apply_sql_block`'s naive `;`-split instead,
    /// which is unsafe past V20 (its `BEGIN...END` trigger body has an
    /// internal `;` — see `apply_sql_block`'s own comment above) but
    /// happened to be safe purely because those 4 call sites' `max_version`
    /// never reached 20. `sqlx::raw_sql` is correct for every range (it's
    /// what production `run_migrations` uses), so routing all 8 through it
    /// here is a behavior-preserving consolidation, not a functional change
    /// to any of the 8 tests' end state.
    async fn pool_migrated_to(max_version: i64) -> sqlx::SqlitePool {
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER PRIMARY KEY,
                description TEXT NOT NULL,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        for &(v, desc, sql) in MIGRATIONS.iter().filter(|(v, _, _)| *v <= max_version) {
            let mut conn = pool.acquire().await.unwrap();
            sqlx::query("PRAGMA foreign_keys = OFF")
                .execute(&mut *conn)
                .await
                .unwrap();
            let mut tx = conn.begin().await.unwrap();
            sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO schema_version(version, description) VALUES (?, ?)")
                .bind(v)
                .bind(desc)
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            sqlx::query("PRAGMA foreign_keys = ON")
                .execute(&mut *conn)
                .await
                .unwrap();
        }

        pool
    }

    #[tokio::test]
    async fn migration_13_users_replace_cards_full_round_trip() {
        // Apply migrations 1..=12 using run_migrations, then seed data, then
        // apply V13 manually so we can assert the before→after shape.
        //
        // We can't use run_migrations for V13 after seeding because run_migrations
        // applies ALL pending migrations in one pass; here we need:
        //   1. run_migrations (applies 1..=12)
        //   2. seed legacy data
        //   3. apply V13 only
        //
        // Approach: use a pool with only migrations 1-12 in MIGRATIONS known to
        // the runner — achieved by running run_migrations (which applies up to
        // the current MIGRATIONS slice = 1..=13), then seeding, then deleting
        // schema_version for 13 and re-running.
        //
        // Simpler: use create_memory_pool + run_migrations to apply 1..=12,
        // seed data that requires cards table, then apply the V13 SQL directly
        // via apply_sql_block, then assert.
        //
        // create_memory_pool().await applies run_migrations immediately.
        // So we need a raw pool without migrations, apply 1..=12, seed, apply 13.

        let pool = pool_migrated_to(12).await;

        // Seed: 1 staff user, 1 linked card (alice), 1 unlinked named card (bob),
        //       1 unlinked nameless card.
        let staff_id: i64 = sqlx::query_scalar(
            "INSERT INTO users(email,name,role) VALUES('staff@x','Staff','staff') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let alice_user: i64 = sqlx::query_scalar(
            "INSERT INTO users(email,name,role) VALUES('alice@x','Alice Old','customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit,
                              first_name,last_name,company,phone,search_text)
             VALUES('CODE1', ?, 0, 12.50, 0, 'Alice', 'Linked', 'Acme', '111', 'alice linked acme')",
        )
        .bind(alice_user)
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit,
                              first_name,last_name,company,phone,search_text)
             VALUES('CODE2', NULL, 0, -3.00, 1, 'Bob', 'Lonely', NULL, '222', 'bob lonely')",
        )
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit,
                              first_name,last_name,company,phone,search_text)
             VALUES('CODE3', NULL, 1, 0.0, 0, NULL, NULL, NULL, NULL, '')",
        )
        .execute(&pool)
        .await
        .unwrap();

        // 4th card: Charlie — linked user with blank first_name/last_name to
        // exercise the COALESCE fallback that preserves users.name.
        let charlie_user: i64 = sqlx::query_scalar(
            "INSERT INTO users(email,name,role) VALUES('charlie@x','Charlie Original','customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit,
                              first_name,last_name,company,phone,search_text)
             VALUES('CODE4', ?, 0, 0.0, 0, NULL, NULL, NULL, NULL, '')",
        )
        .bind(charlie_user)
        .execute(&pool)
        .await
        .unwrap();

        // Insert a transaction tied to bob's card (no user_id yet — legacy shape).
        let bob_card_id: i64 = sqlx::query_scalar("SELECT id FROM cards WHERE barcode='CODE2'")
            .fetch_one(&pool)
            .await
            .unwrap();

        let bob_txn_id: i64 = sqlx::query_scalar(
            "INSERT INTO transactions(card_id, staff_id, amount, action)
             VALUES(?, ?, -1.50, 'charge') RETURNING id",
        )
        .bind(bob_card_id)
        .bind(staff_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // Issue #69: orphan transaction (card_id NULL, user_id NULL) must
        // resolve to the synthetic '(deleted)' user via the step-5 fallback.
        let orphan_txn_id: i64 = sqlx::query_scalar(
            "INSERT INTO transactions(card_id, user_id, staff_id, amount, action)
             VALUES(NULL, NULL, ?, -5.00, 'charge') RETURNING id",
        )
        .bind(staff_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // Seed a persistent_booking for Bob's card (CODE2). Use whatever
        // template V6 seeded rather than assuming a specific id.
        let template_id: i64 = sqlx::query_scalar("SELECT id FROM class_templates LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        let bob_pb_id: i64 = sqlx::query_scalar(
            "INSERT INTO persistent_bookings(card_id, template_id)
             VALUES(?, ?) RETURNING id",
        )
        .bind(bob_card_id)
        .bind(template_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // Issue #70: orphan persistent_booking (card_id points to non-existent
        // cards row 999) must resolve to the synthetic '(deleted)' user via
        // the step-7b LEFT JOIN + COALESCE fallback. 999 is chosen because
        // CODE1..CODE4 occupy ids 1..4; 999 is guaranteed unused.
        //
        // V12 schema declares persistent_bookings.card_id NOT NULL REFERENCES
        // cards(id), so under normal FK enforcement this insert would fail.
        // We disable FK temporarily to mimic the dangling-card_id scenario the
        // production fix is defensive against (e.g. legacy mdbtools import or
        // external SQLite edit that bypassed FK enforcement).
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&pool)
            .await
            .unwrap();
        let orphan_pb_id: i64 = sqlx::query_scalar(
            "INSERT INTO persistent_bookings(card_id, template_id)
             VALUES(999, ?) RETURNING id",
        )
        .bind(template_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await
            .unwrap();

        // Apply V13.
        let v13_sql = MIGRATIONS.iter().find(|(v, _, _)| *v == 13).unwrap().2;
        apply_sql_block(&pool, v13_sql).await;

        // ── Assertions ──────────────────────────────────────────────────

        // Total users: staff + alice + bob + nameless + charlie = 5.
        let users_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            users_total, 6,
            "staff + alice + bob + nameless + charlie + (deleted)"
        );

        // Alice: credit and card_code promoted from linked card.
        let alice_credit: f64 =
            sqlx::query_scalar("SELECT credit FROM users WHERE email='alice@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!((alice_credit - 12.50).abs() < 1e-9, "alice credit mismatch");

        let alice_card: String =
            sqlx::query_scalar("SELECT card_code FROM users WHERE email='alice@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(alice_card, "CODE1");

        // Alice: name promoted from card first+last (overrides the original users.name).
        let alice_name: String = sqlx::query_scalar("SELECT name FROM users WHERE email='alice@x'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            alice_name, "Alice Linked",
            "card first+last name overrides existing user.name"
        );

        // Alice: phone COALESCE — alice had NULL in users, card had '111' → result '111'.
        let alice_phone: Option<String> =
            sqlx::query_scalar("SELECT phone FROM users WHERE email='alice@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(alice_phone.as_deref(), Some("111"));

        // Alice: company from card.
        let alice_company: Option<String> =
            sqlx::query_scalar("SELECT company FROM users WHERE email='alice@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(alice_company.as_deref(), Some("Acme"));

        // Alice: search_text from card.
        let alice_search: Option<String> =
            sqlx::query_scalar("SELECT search_text FROM users WHERE email='alice@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(alice_search.as_deref(), Some("alice linked acme"));

        // Bob: email NULL, credit preserved, blocked=0, name assembled from first+last.
        let bob: (Option<String>, f64, i64, String) = sqlx::query_as(
            "SELECT email, credit, blocked, name FROM users WHERE card_code='CODE2'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(bob.0.is_none(), "bob has no email");
        assert!((bob.1 - (-3.00)).abs() < 1e-9, "bob credit mismatch");
        assert_eq!(bob.2, 0, "bob blocked mismatch");
        assert_eq!(bob.3, "Bob Lonely", "bob name mismatch");

        // Bob: allow_debit=1 (promoted from card).
        let bob_allow_debit: i64 =
            sqlx::query_scalar("SELECT allow_debit FROM users WHERE card_code='CODE2'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(bob_allow_debit, 1);

        // Bob: phone='222' (promoted from card).
        let bob_phone: Option<String> =
            sqlx::query_scalar("SELECT phone FROM users WHERE card_code='CODE2'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(bob_phone.as_deref(), Some("222"));

        // Nameless card: name falls back to '(no name)'.
        let nameless_name: String =
            sqlx::query_scalar("SELECT name FROM users WHERE card_code='CODE3'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(nameless_name, "(no name)");

        // Charlie: blank card first+last → COALESCE falls back to users.name.
        let charlie_name: String =
            sqlx::query_scalar("SELECT name FROM users WHERE email='charlie@x'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            charlie_name, "Charlie Original",
            "blank card first+last preserves users.name fallback"
        );

        // Bob's user_id (used for both transaction and persistent_booking assertions).
        let bob_user: i64 = sqlx::query_scalar("SELECT id FROM users WHERE card_code='CODE2'")
            .fetch_one(&pool)
            .await
            .unwrap();

        // Bob's transaction now has user_id (not card_id). Filter by captured
        // bob_txn_id rather than LIMIT 1 — with the orphan transaction also
        // seeded, LIMIT 1 would be physical-row-order dependent.
        let txn_user: i64 = sqlx::query_scalar("SELECT user_id FROM transactions WHERE id = ?")
            .bind(bob_txn_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            txn_user, bob_user,
            "transaction.user_id must point to bob's new user row"
        );

        // cards table is gone.
        let cards_table: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='cards'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(cards_table.is_none(), "cards table must be dropped");

        // transactions has no card_id column.
        let cols: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('transactions')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !cols.contains(&"card_id".to_string()),
            "transactions.card_id must be dropped; found cols: {cols:?}"
        );

        // bookings has no card_id column.
        let bcols: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('bookings')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !bcols.contains(&"card_id".to_string()),
            "bookings.card_id must be dropped; found cols: {bcols:?}"
        );

        // persistent_bookings table still exists.
        let pb_table: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='persistent_bookings'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(
            pb_table.is_some(),
            "persistent_bookings table must survive V13"
        );

        // persistent_bookings has no card_id column.
        let pb_cols: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('persistent_bookings')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !pb_cols.contains(&"card_id".to_string()),
            "persistent_bookings.card_id must be dropped after V13; found: {pb_cols:?}"
        );
        assert!(
            pb_cols.contains(&"user_id".to_string()),
            "persistent_bookings must have user_id column after V13; found: {pb_cols:?}"
        );

        // Bob's PB carries the same id across V13 because step 7b preserves pb.id.
        // Filtering by id (not user_id) makes the assertion non-tautological.
        let bob_pb_user: i64 =
            sqlx::query_scalar("SELECT user_id FROM persistent_bookings WHERE id = ?")
                .bind(bob_pb_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            bob_pb_user, bob_user,
            "persistent_bookings.user_id for Bob's PB must point to Bob's new user row"
        );

        // Exactly one persistent_booking row survived (no duplication, no loss).
        let pb_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM persistent_bookings")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            pb_count, 2,
            "Bob's PB + orphan-999 PB must both survive V13 (no INNER JOIN drop)"
        );

        // ── Orphan-fallback assertions (#69, #70) ──────────────────────────
        // The synthetic '(deleted)' user exists.
        // Exactly one '(deleted)' user must exist (single conditional INSERT
        // in step 5; the LIMIT 1 on the next query mirrors prod SQL idiom).
        let deleted_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE name = '(deleted)'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(deleted_count, 1, "exactly one '(deleted)' user expected");

        let deleted_user_id: i64 = sqlx::query_scalar(
            "SELECT id FROM users WHERE name = '(deleted)' ORDER BY id DESC LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // Issue #69: the orphan transaction maps to the deleted user.
        let orphan_txn_user: i64 =
            sqlx::query_scalar("SELECT user_id FROM transactions WHERE id = ?")
                .bind(orphan_txn_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            orphan_txn_user, deleted_user_id,
            "orphan transaction (card_id=NULL) must map to '(deleted)' user via step-5 fallback"
        );

        // Issue #70: the orphan persistent_booking maps to the deleted user.
        let orphan_pb_user: i64 =
            sqlx::query_scalar("SELECT user_id FROM persistent_bookings WHERE id = ?")
                .bind(orphan_pb_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            orphan_pb_user, deleted_user_id,
            "orphan persistent_booking (card_id=999) must map to '(deleted)' user via step-7b LEFT JOIN + COALESCE"
        );

        // idx_persistent_bookings_user_id_template_id_active exists.
        let pb_idx: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='index'
             AND name='idx_persistent_bookings_user_id_template_id_active'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(
            pb_idx.is_some(),
            "idx_persistent_bookings_user_id_template_id_active must exist after V13"
        );

        // idx_bookings_uncharged_future exists.
        let bu_idx: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='index'
             AND name='idx_bookings_uncharged_future'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(
            bu_idx.is_some(),
            "idx_bookings_uncharged_future must be recreated after V13 bookings rebuild"
        );

        // PRAGMA foreign_key_check must return no rows (no broken FKs).
        let fk_violations: Vec<(String, i64, String, i64)> =
            sqlx::query_as("PRAGMA foreign_key_check")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            fk_violations.is_empty(),
            "PRAGMA foreign_key_check must return no rows after V13; violations: {fk_violations:?}"
        );

        // PRAGMA integrity_check.
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(integrity, "ok", "integrity_check must pass after V13");
    }

    /// Issue #322: V13's card→user promotion (step 2, ~line 478) reads
    /// `credit`/`card_code`/`blocked`/`allow_debit`/`company`/`search_text`
    /// off `cards` via unguarded scalar subqueries (no LIMIT/ORDER BY/
    /// aggregate). If a user has 2+ linked cards, SQLite silently picks one
    /// arbitrary row per column instead of erroring — the other card(s)'
    /// data (credit!) is destroyed with no error, no log, since `cards` is
    /// DROPped in the very same migration transaction.
    ///
    /// V13's own SQL can't be edited (already applied on production,
    /// protected by the V19 checksum tamper-detection guard below) — so the
    /// fix is a precondition check `run_migrations` (db/mod.rs) runs
    /// immediately before attempting V13: refuse to apply it at all while
    /// any user has 2+ linked cards, converting the silent corruption into
    /// a loud, safe failure. This test drives the REAL `run_migrations`
    /// entry point (not `apply_sql_block`, which bypasses the runner) to
    /// prove that guard exists.
    #[tokio::test]
    async fn v13_refuses_to_apply_when_a_user_has_two_linked_cards() {
        // Apply migrations 1..=12 manually so we can seed dangerous `cards`
        // data before letting the REAL run_migrations attempt V13.
        let pool = pool_migrated_to(12).await;

        // Seed one user with TWO linked cards — the dangerous precondition.
        let user_id: i64 = sqlx::query_scalar(
            "INSERT INTO users(email,name,role) VALUES('dup@x','Dup User','customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit)
             VALUES('DUPE1', ?, 0, 10.0, 0)",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO cards(barcode,user_id,blocked,credit,allow_debit)
             VALUES('DUPE2', ?, 0, 25.0, 0)",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

        // The REAL migration runner (crate::db::run_migrations) must refuse
        // to proceed instead of silently applying V13's lossy promotion.
        let result = run_migrations(&pool).await;
        let err = result
            .expect_err("run_migrations must refuse to apply V13 while a user has 2+ linked cards");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("2+ linked cards"),
            "error should explain the dangerous precondition, got: {msg}"
        );
        assert!(
            msg.contains("322"),
            "error should reference issue #322, got: {msg}"
        );

        // V13 must NOT have been committed: `cards` must still exist with
        // both rows intact — no partial/lossy promotion, no drop.
        let cards_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cards")
            .fetch_one(&pool)
            .await
            .expect("cards table must still exist — V13 must not have committed");
        assert_eq!(
            cards_count, 2,
            "both cards must survive untouched — no partial/lossy promotion"
        );

        let applied_max: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_version")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            applied_max, 12,
            "schema_version must not record V13 as applied"
        );
    }

    #[tokio::test]
    async fn v14_renames_monthly_pass_label() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        // The monthly_pass row now reads the corrected Slovak label.
        let pass_name: String =
            sqlx::query_scalar("SELECT name_sk FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(pass_name, "Mesačná permanentka");

        // Other service rows are NOT touched by V14 — kills mutants that
        // broaden the WHERE clause (e.g. `LIKE '%preplatok%'`).
        for n_sk in [
            "Spinning",
            "Fitness",
            "Občerstvenie",
            "Doplnky výživy",
            "Aktivácia karty",
        ] {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name_sk = ?")
                .bind(n_sk)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 1, "service '{n_sk}' must be unchanged after V14");
        }

        // No row still carries the old Slovak label.
        let stale: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name_sk = 'Mesačný preplatok'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(stale, 0, "no services row should still carry the old label");

        // Idempotency: running the chain a second time must not error and
        // must not re-mutate the row.
        run_migrations(&pool).await.unwrap();
        let pass_name_again: String =
            sqlx::query_scalar("SELECT name_sk FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(pass_name_again, "Mesačná permanentka");
    }

    #[tokio::test]
    async fn v15_adds_users_deleted_at_column() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<(String,)> = sqlx::query_as("SELECT name FROM pragma_table_info('users')")
            .fetch_all(&pool)
            .await
            .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        assert!(
            names.contains(&"deleted_at"),
            "users.deleted_at column missing; found columns: {names:?}"
        );
    }

    #[tokio::test]
    async fn v15_retires_synthetic_deleted_user() {
        // V13 inserts the synthetic '(deleted)' user ONLY when orphan transactions
        // exist (user_id IS NULL). We must seed an orphan before V13 runs, or the
        // '(deleted)' row is never created and V15's UPDATE never fires — making
        // any assertion vacuously true.
        //
        // Strategy (mirrors migration_13_users_replace_cards_full_round_trip):
        //   1. Raw pool — no auto-migrations.
        //   2. Bootstrap schema_version.
        //   3. Apply migrations 1..=12 (cards table still exists).
        //   4. Seed a staff user + an orphan transaction (card_id=NULL, user_id=NULL).
        //   5. Apply V13 → synthetic '(deleted)' user created, orphan mapped to it.
        //   6. Apply V14, V15.
        //   7. Assert '(deleted)' user EXISTS and has deleted_at IS NOT NULL.
        //      fetch_one (not fetch_optional) — row absence must fail the test.
        let pool = pool_migrated_to(12).await;

        // Seed a minimal staff user (required by transactions.staff_id FK).
        let staff_id: i64 = sqlx::query_scalar(
            "INSERT INTO users(email, name, role) VALUES('staff@v15', 'Staff', 'staff') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // Seed an orphan transaction: card_id=NULL, user_id=NULL.
        // This is the condition V13 detects to create the synthetic '(deleted)' user.
        // Disable FK enforcement temporarily so the NULL card_id doesn't violate
        // any constraint that might be strict on this column.
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO transactions(card_id, user_id, staff_id, amount, action)
             VALUES(NULL, NULL, ?, -1.00, 'charge')",
        )
        .bind(staff_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await
            .unwrap();

        // Apply V13: detects orphan → inserts '(deleted)' user, maps orphan to it.
        let v13_sql = MIGRATIONS.iter().find(|(v, _, _)| *v == 13).unwrap().2;
        apply_sql_block(&pool, v13_sql).await;
        sqlx::query("INSERT INTO schema_version(version, description) VALUES (13, 'V13')")
            .execute(&pool)
            .await
            .unwrap();

        // Apply V14, then V15.
        for &(v, desc, sql) in MIGRATIONS.iter().filter(|(v, _, _)| *v == 14 || *v == 15) {
            apply_sql_block(&pool, sql).await;
            sqlx::query("INSERT INTO schema_version(version, description) VALUES (?, ?)")
                .bind(v)
                .bind(desc)
                .execute(&pool)
                .await
                .unwrap();
        }

        // V15's UPDATE must have set deleted_at on the synthetic '(deleted)' user.
        // fetch_one (not fetch_optional): if the row is absent the test must fail,
        // because V13 was guaranteed to create it given our seeded orphan.
        let row: (i64, Option<String>) = sqlx::query_as(
            "SELECT id, deleted_at FROM users WHERE name = '(deleted)' ORDER BY id DESC LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            row.1.is_some(),
            "V15 must set deleted_at on the synthetic (deleted) user"
        );
    }

    #[tokio::test]
    async fn v15_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // Second run is a no-op via the migration runner's version-table guard.
        run_migrations(&pool).await.unwrap();
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pragma_table_info('users') WHERE name = 'deleted_at'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            count, 1,
            "users.deleted_at must exist exactly once after re-run"
        );
    }

    // V16 — door self-entry -----------------------------------------------

    #[tokio::test]
    async fn v16_adds_allow_self_entry_column() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let cols: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, type FROM pragma_table_info('users') WHERE name = 'allow_self_entry'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(cols.len(), 1, "allow_self_entry column must exist");
        assert_eq!(cols[0].1, "INTEGER", "column type must be INTEGER");
    }

    #[tokio::test]
    async fn v16_creates_single_entry_kind() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let n: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'single_entry'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(n, 1, "exactly one services row with kind='single_entry'");

        let name_sk: String =
            sqlx::query_scalar("SELECT name_sk FROM services WHERE kind = 'single_entry'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(name_sk, "Fitness", "name_sk preserved across migration");
    }

    #[tokio::test]
    async fn v16_monthly_pass_unique_index_still_enforced() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let err = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('monthly_pass', 'Druhy', 'Second', 99.0)",
        )
        .execute(&pool)
        .await
        .expect_err("expected unique-index violation");
        let msg = format!("{err:?}").to_lowercase();
        assert!(
            msg.contains("unique") || msg.contains("constraint"),
            "expected unique-index error, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v16_is_idempotent_on_rerun() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("first run");
        run_migrations(&pool).await.expect("second run");
        let n: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'single_entry'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(n, 1, "still exactly one single_entry row after re-run");
    }

    /// #339 regression: V16's `UPDATE services SET kind = 'single_entry'
    /// WHERE name_sk = 'Fitness'` has no row-count guard. If the seeded
    /// Fitness row's Slovak name was renamed before V16 actually runs (an
    /// admin edit between merge and deploy), the UPDATE silently matches
    /// zero rows and `run_migrations` used to report success anyway — the
    /// exact "the retag quietly never happened" gap this issue closes.
    /// Rename the row BEFORE applying V16 (not after, which would just be
    /// an ordinary admin edit V16 already isn't watching for) and assert
    /// `run_migrations` now refuses to proceed instead of silently
    /// recording V16 as applied.
    #[tokio::test]
    async fn v16_postcondition_fails_loudly_when_fitness_retag_matches_zero_rows() {
        let pool = pool_migrated_to(15).await;

        // Simulate the pre-deploy rename race: the seeded Fitness row no
        // longer carries the literal name_sk V16's UPDATE matches on.
        sqlx::query(
            "UPDATE services SET name_sk = 'Renamed Before Deploy' WHERE name_sk = 'Fitness'",
        )
        .execute(&pool)
        .await
        .unwrap();

        let result = run_migrations(&pool).await;
        let err = result.expect_err(
            "run_migrations must refuse to apply V16 when its Fitness retag matches zero rows",
        );
        let msg = format!("{err:#}");
        assert!(
            msg.contains("single_entry") && msg.contains("zero rows"),
            "error should explain the V16 post-condition failure, got: {msg}"
        );
        assert!(
            msg.contains("339"),
            "error should reference issue #339, got: {msg}"
        );

        // V16 must NOT have been committed: schema_version stops at 15.
        let applied_max: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_version")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            applied_max, 15,
            "schema_version must not record V16 as applied"
        );

        // And the rebuild-table side effects (widened CHECK, monthly_pass
        // index) must not have leaked out of the rolled-back transaction
        // either — services still has the pre-V16 shape (no single_entry
        // rows at all, the renamed row still sitting at kind='generic').
        let single_entry_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'single_entry'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            single_entry_count, 0,
            "the failed migration's table rebuild must have rolled back entirely"
        );
    }

    // V17 — login_tokens (magic-link) ---------------------------------

    #[tokio::test]
    async fn v17_creates_login_tokens_table_with_expected_columns() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('login_tokens')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        for c in [
            "id",
            "user_id",
            "token_hash",
            "purpose",
            "created_at",
            "expires_at",
            "used_at",
        ] {
            assert!(
                names.contains(&c),
                "login_tokens missing column {c}: {names:?}"
            );
        }
    }

    #[tokio::test]
    async fn v17_purpose_check_rejects_unknown_value() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // Seed a user so the FK is satisfied — isolates the CHECK failure.
        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v17-check@x', 'V17', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let res = sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'hash-a', 'reset', datetime('now', '+1 day'))",
        )
        .bind(uid)
        .execute(&pool)
        .await;
        let msg = format!("{:?}", res.expect_err("unknown purpose must be rejected"));
        assert!(
            msg.to_uppercase().contains("CHECK"),
            "expected CHECK violation, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v17_token_hash_is_unique() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v17-uniq@x', 'V17', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'dup-hash', 'invite', datetime('now', '+1 day'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("first insert must succeed");
        let res = sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'dup-hash', 'login', datetime('now', '+1 day'))",
        )
        .bind(uid)
        .execute(&pool)
        .await;
        let msg = format!(
            "{:?}",
            res.expect_err("duplicate token_hash must be rejected")
        )
        .to_lowercase();
        assert!(
            msg.contains("unique") || msg.contains("constraint"),
            "expected UNIQUE violation, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v17_creates_user_index() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let idx: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='login_tokens'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(
            idx.iter().any(|(n,)| n == "idx_login_tokens_user"),
            "idx_login_tokens_user missing; found: {idx:?}"
        );
    }

    #[tokio::test]
    async fn v17_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        // Second run must not error — schema_version gates V17 to a no-op.
        run_migrations(&pool).await.unwrap();
        let tbl: Option<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='login_tokens'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(tbl.is_some(), "login_tokens must still exist after re-run");
    }

    // V19 — schema_version checksum column (#170) ------------------------

    /// #170 genuine upgrade path: a real pre-V19 database where
    /// `schema_version` was populated by migrations 1..=18 the way an OLDER
    /// binary actually did it — via the plain `(version, description)`
    /// INSERT, with NO `checksum` column existing on the table AT ALL (not
    /// just NULL — the column itself is absent, mirroring `create_pool`'s
    /// production schema_version bootstrap before this feature shipped).
    ///
    /// This is the scenario the independent review flagged as untested: the
    /// other #170 tests in db::tests all start from a version=0 pool and run
    /// the FULL 1..=19 chain in one `run_migrations` call, which only
    /// exercises the mid-loop path (V19's own ALTER happening partway
    /// through the SAME run that also applies 1..18). Here, 1..=18 are
    /// already committed in a SEPARATE, EARLIER step — closer to what
    /// actually happens in production when this binary is deployed onto an
    /// existing v18 database.
    #[tokio::test]
    async fn v19_checksum_backfills_on_genuine_upgrade_from_v18() {
        // Bootstrap schema_version exactly as it looked BEFORE V19 — no
        // checksum column at all (mirrors run_migrations' own
        // CREATE TABLE IF NOT EXISTS, pre-#170) — and apply 1..=18 the way
        // an older binary already committed them, never touching a
        // checksum column, because on THIS binary's schema_version table
        // there isn't one yet.
        let pool = pool_migrated_to(18).await;

        // Sanity: confirm the pre-upgrade state genuinely has no checksum
        // column yet (not just NULL values) — otherwise this test would not
        // be exercising what it claims to.
        let cols_before: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('schema_version')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !cols_before.iter().any(|(n,)| n == "checksum"),
            "test setup: schema_version must not have a checksum column yet"
        );

        // Deploy the new binary: run_migrations applies the outstanding
        // migrations from v19 up (V19 adds the checksum column via ALTER; any
        // later versions follow), then backfills checksums for every registered
        // migration — no error. The assertions below iterate all of MIGRATIONS
        // dynamically, so they stay correct as new versions are appended.
        run_migrations(&pool).await.unwrap();

        let cols_after: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('schema_version')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            cols_after.iter().any(|(n,)| n == "checksum"),
            "schema_version must gain a checksum column after upgrading through V19"
        );

        for &(version, _description, sql) in MIGRATIONS {
            let expected = crate::db::sha256_hex(sql);
            let stored: Option<String> =
                sqlx::query_scalar("SELECT checksum FROM schema_version WHERE version = ?")
                    .bind(version)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(
                stored,
                Some(expected),
                "migration v{version} must have a correct checksum after the genuine upgrade"
            );
        }
    }

    // V21 — login code purpose + attempts (#227) --------------------------

    async fn seed_login_token_user(pool: &sqlx::SqlitePool, email: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES (?, 'V21', 'customer') RETURNING id",
        )
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn v21_purpose_check_accepts_code() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid = seed_login_token_user(&pool, "v21-code@x").await;
        // The widened CHECK must now accept a 'code' row.
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'code-hash', 'code', datetime('now', '+10 minutes'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("purpose='code' must be accepted after V21");
    }

    #[tokio::test]
    async fn v21_still_accepts_invite_and_login_purposes() {
        // Widening the CHECK must not drop the original two purposes.
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid = seed_login_token_user(&pool, "v21-both@x").await;
        for purpose in ["invite", "login"] {
            sqlx::query(
                "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
                 VALUES (?, ?, ?, datetime('now', '+1 day'))",
            )
            .bind(uid)
            .bind(format!("hash-{purpose}"))
            .bind(purpose)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("purpose='{purpose}' must still be accepted: {e:?}"));
        }
    }

    #[tokio::test]
    async fn v21_purpose_check_rejects_unknown_value() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid = seed_login_token_user(&pool, "v21-bad@x").await;
        let res = sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'x', 'bogus', datetime('now', '+1 day'))",
        )
        .bind(uid)
        .execute(&pool)
        .await;
        let msg = format!("{:?}", res.expect_err("unknown purpose must be rejected"));
        assert!(
            msg.to_uppercase().contains("CHECK"),
            "expected CHECK violation, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v21_adds_attempts_column_defaulting_to_zero() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('login_tokens')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            cols.iter().any(|(n,)| n == "attempts"),
            "login_tokens.attempts column missing after V21; found: {cols:?}"
        );
        let uid = seed_login_token_user(&pool, "v21-attempts@x").await;
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'a', 'code', datetime('now', '+10 minutes'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();
        let attempts: i64 =
            sqlx::query_scalar("SELECT attempts FROM login_tokens WHERE token_hash = 'a'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(attempts, 0, "a fresh code row must default attempts to 0");
    }

    #[tokio::test]
    async fn v21_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();
        let tbl: Option<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='login_tokens'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(tbl.is_some(), "login_tokens must still exist after re-run");
        // The index survives the rebuild too.
        let idx: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='login_tokens'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(
            idx.iter().any(|(n,)| n == "idx_login_tokens_user"),
            "idx_login_tokens_user must survive the V21 rebuild; found: {idx:?}"
        );
    }

    /// Genuine upgrade from a real pre-V21 database (login_tokens in its V17
    /// shape, populated with rows) — the table rebuild must PRESERVE every
    /// existing invite/login row (id + hash + purpose + expiry intact, attempts
    /// backfilled to 0) rather than truncating them. Mirrors the
    /// v19-genuine-upgrade idiom: apply 1..=20 as an older binary committed
    /// them, seed rows, THEN run_migrations applies only V21.
    #[tokio::test]
    async fn v21_preserves_existing_rows_on_genuine_upgrade_from_v20() {
        let pool = pool_migrated_to(20).await;

        // Pre-upgrade: login_tokens has NO attempts column yet.
        let cols_before: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('login_tokens')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !cols_before.iter().any(|(n,)| n == "attempts"),
            "test setup: login_tokens must not have an attempts column before V21"
        );

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v21-upgrade@x', 'U', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'invite-hash', 'invite', datetime('now', '+14 days')),
                    (?, 'login-hash', 'login', datetime('now', '+1 day'))",
        )
        .bind(uid)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        // Both pre-existing rows survive the rebuild, keeping their purpose,
        // with attempts backfilled to 0.
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT token_hash, purpose, attempts FROM login_tokens ORDER BY token_hash",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                ("invite-hash".to_string(), "invite".to_string(), 0),
                ("login-hash".to_string(), "login".to_string(), 0),
            ],
            "V21 must preserve pre-existing invite/login rows and backfill attempts=0"
        );

        // And the widened CHECK now accepts a 'code' row.
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'code-hash', 'code', datetime('now', '+10 minutes'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("purpose='code' must be accepted after the genuine V21 upgrade");
    }

    // ── V22: install-token columns (#261) ──────────────────────────────────

    #[tokio::test]
    async fn v22_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();
        let tbl: Option<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='login_tokens'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(tbl.is_some(), "login_tokens must still exist after re-run");
        let idx: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='index' AND tbl_name='login_tokens'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(
            idx.iter().any(|(n,)| n == "idx_login_tokens_user"),
            "idx_login_tokens_user must survive the V22 rebuild; found: {idx:?}"
        );
    }

    #[tokio::test]
    async fn v22_adds_last_used_at_and_revoked_at_columns() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('login_tokens')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let names: Vec<&str> = cols.iter().map(|(n,)| n.as_str()).collect();
        assert!(
            names.contains(&"last_used_at"),
            "login_tokens.last_used_at column missing after V22; found: {names:?}"
        );
        assert!(
            names.contains(&"revoked_at"),
            "login_tokens.revoked_at column missing after V22; found: {names:?}"
        );
    }

    /// Genuine upgrade from a real pre-V22 database (login_tokens in its V21
    /// shape, populated with rows across every purpose) — the rebuild must
    /// PRESERVE every existing row (attempts intact) and backfill
    /// last_used_at/revoked_at to NULL, rather than truncating anything.
    /// Mirrors the v21-genuine-upgrade idiom: apply 1..=21 as an older binary
    /// committed them, seed rows, THEN run_migrations applies only V22.
    #[tokio::test]
    async fn v22_preserves_existing_rows_on_genuine_upgrade_from_v21() {
        let pool = pool_migrated_to(21).await;

        let cols_before: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('login_tokens')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !cols_before.iter().any(|(n,)| n == "last_used_at"),
            "test setup: login_tokens must not have last_used_at before V22"
        );

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v22-upgrade@x', 'U', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at, attempts)
             VALUES (?, 'login-hash', 'login', datetime('now', '+1 day'), 0),
                    (?, 'code-hash', 'code', datetime('now', '+10 minutes'), 2)",
        )
        .bind(uid)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        // clippy::type_complexity: name the row shape instead of a bare
        // 5-element tuple type.
        type V22Row = (String, String, i64, Option<String>, Option<String>);
        let rows: Vec<V22Row> = sqlx::query_as(
            "SELECT token_hash, purpose, attempts, last_used_at, revoked_at
             FROM login_tokens ORDER BY token_hash",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                ("code-hash".to_string(), "code".to_string(), 2, None, None),
                ("login-hash".to_string(), "login".to_string(), 0, None, None),
            ],
            "V22 must preserve pre-existing rows and backfill last_used_at/revoked_at=NULL"
        );

        // The widened CHECK now accepts an 'install' row.
        sqlx::query(
            "INSERT INTO login_tokens (user_id, token_hash, purpose, expires_at)
             VALUES (?, 'install-hash', 'install', datetime('now', '+365 days'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("purpose='install' must be accepted after the genuine V22 upgrade");
    }

    // ── V23: push_subscriptions + push_notify_log (#264) ───────────────────

    #[tokio::test]
    async fn v23_creates_push_subscriptions_and_notify_log_tables() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v23@x', 'V23', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth)
             VALUES (?, 'https://push.example/abc', 'p256dh-key', 'auth-secret')",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("push_subscriptions insert must succeed after V23");

        sqlx::query(
            "INSERT INTO push_notify_log (user_id, reason, last_notified_at)
             VALUES (?, 'low_credit', datetime('now'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("push_notify_log insert must succeed after V23");
    }

    #[tokio::test]
    async fn v23_push_notify_log_rejects_unknown_reason() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v23-reason@x', 'V23', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let result = sqlx::query(
            "INSERT INTO push_notify_log (user_id, reason, last_notified_at)
             VALUES (?, 'bogus_reason', datetime('now'))",
        )
        .bind(uid)
        .execute(&pool)
        .await;

        assert!(
            result.is_err(),
            "the CHECK constraint must reject a reason outside ('low_credit', 'pass_expiring')"
        );
    }

    #[tokio::test]
    async fn v23_push_subscriptions_endpoint_is_unique() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v23-uniq@x', 'V23', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth)
             VALUES (?, 'https://push.example/dup', 'k1', 'a1')",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();

        let result = sqlx::query(
            "INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth)
             VALUES (?, 'https://push.example/dup', 'k2', 'a2')",
        )
        .bind(uid)
        .execute(&pool)
        .await;

        assert!(
            result.is_err(),
            "endpoint must be UNIQUE across push_subscriptions"
        );
    }

    #[tokio::test]
    async fn v23_is_idempotent() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool)
            .await
            .expect("re-running migrations must be a no-op, not an error");
    }

    // ── V24: push_notify_log.sent_count (#264 follow-up) ────────────────────

    #[tokio::test]
    async fn v24_adds_sent_count_column_defaulting_to_zero() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v24@x', 'V24', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO push_notify_log (user_id, reason, last_notified_at)
             VALUES (?, 'low_credit', datetime('now'))",
        )
        .bind(uid)
        .execute(&pool)
        .await
        .expect("insert must succeed without specifying sent_count (DEFAULT 0)");

        let sent_count: i64 = sqlx::query_scalar(
            "SELECT sent_count FROM push_notify_log WHERE user_id = ? AND reason = 'low_credit'",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(sent_count, 0, "sent_count must default to 0");
    }

    // ── V25: transactions(user_id) index (#264 review finding) ─────────────

    #[tokio::test]
    async fn v25_creates_the_transactions_user_id_index() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let name: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'idx_transactions_user_id'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert_eq!(
            name.as_deref(),
            Some("idx_transactions_user_id"),
            "V25 must create the index"
        );
    }

    // ── V26: transactions.is_door_press column + backfill (#328) ───────────

    #[tokio::test]
    async fn v26_new_transactions_default_is_door_press_to_zero() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v26@x', 'V26', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let is_door_press: i64 = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, amount, action) VALUES (?, 0.0, 'visit') \
             RETURNING is_door_press",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .expect("insert must succeed without specifying is_door_press (DEFAULT 0)");
        assert_eq!(is_door_press, 0, "is_door_press must default to 0");
    }

    /// Simulates a genuine upgrade from V25: pre-existing rows written before
    /// this migration existed (one door-prefixed, one not, one with no note
    /// at all) must be classified correctly by the backfill, matching
    /// exactly what `note LIKE 'door:%'` would have classified them as
    /// before V26 — this preserves door.rs's/payments.rs's existing
    /// same-day-count and duplicate-visit-source behavior for historical
    /// data across the upgrade.
    #[tokio::test]
    async fn v26_backfills_is_door_press_from_pre_existing_door_prefixed_notes() {
        // Apply 1..=25 the way run_migrations does.
        let pool = pool_migrated_to(25).await;

        let cols_before: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('transactions')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(
            !cols_before.iter().any(|(n,)| n == "is_door_press"),
            "test setup: transactions must not have is_door_press before V26"
        );

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v26-upgrade@x', 'U', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO transactions (user_id, amount, action, note) VALUES \
                (?, 0.0, 'visit', 'door: 1st'), \
                (?, 0.0, 'charge', 'door: 2nd'), \
                (?, -3.0, 'charge', 'refreshments'), \
                (?, 20.0, 'topup', NULL)",
        )
        .bind(uid)
        .bind(uid)
        .bind(uid)
        .bind(uid)
        .execute(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        let rows: Vec<(Option<String>, i64)> = sqlx::query_as(
            "SELECT note, is_door_press FROM transactions WHERE user_id = ? ORDER BY id",
        )
        .bind(uid)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                (Some("door: 1st".to_string()), 1),
                (Some("door: 2nd".to_string()), 1),
                (Some("refreshments".to_string()), 0),
                (None, 0),
            ],
            "V26 must backfill is_door_press=1 for exactly the pre-existing \
             door-prefixed-note rows, matching the old note LIKE 'door:%' classification"
        );
    }

    // V27 — services: widen kind CHECK to 'group_class' + retag Spinning (#329) ----

    #[tokio::test]
    async fn v27_retags_spinning_to_group_class() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'group_class'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "exactly one services row with kind='group_class'");

        let name_sk: String =
            sqlx::query_scalar("SELECT name_sk FROM services WHERE kind = 'group_class'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(name_sk, "Spinning", "name_sk preserved across migration");
    }

    #[tokio::test]
    async fn v27_kind_check_rejects_unknown_value() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let res = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('foobar', 'X', 'Y', 1.0)",
        )
        .execute(&pool)
        .await;
        assert!(
            res.is_err(),
            "widened kind CHECK must still reject an unknown value"
        );
    }

    #[tokio::test]
    async fn v27_kind_check_accepts_group_class() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        // V27's own step 5 already retags the seeded Spinning row to
        // kind='group_class', and V27's own step 3 adds a partial UNIQUE
        // index on kind='group_class' — so a second insert here would fail
        // on THAT unique index, not on the CHECK constraint this test
        // exists to verify (the unique-index behavior has its own dedicated
        // test, v27_group_class_unique_index_enforced, right below). Remove
        // the pre-existing row first so this insert isolates the CHECK.
        sqlx::query("DELETE FROM services WHERE kind = 'group_class'")
            .execute(&pool)
            .await
            .unwrap();
        let res = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('group_class', 'Ine', 'Other', 1.0)",
        )
        .execute(&pool)
        .await;
        assert!(res.is_ok(), "widened kind CHECK must accept 'group_class'");
    }

    #[tokio::test]
    async fn v27_monthly_pass_unique_index_still_enforced_after_rebuild() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let err = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('monthly_pass', 'Druhy', 'Second', 99.0)",
        )
        .execute(&pool)
        .await
        .expect_err("expected unique-index violation");
        let msg = format!("{err:?}").to_lowercase();
        assert!(
            msg.contains("unique") || msg.contains("constraint"),
            "expected unique-index error, got: {msg}"
        );
    }

    /// Review finding on #329: `jobs/charger.rs`'s Spinning-price lookup and
    /// `routes/door.rs`'s Fitness self-entry lookup each resolve exactly ONE
    /// row by `kind` alone — before this, nothing at the DB level backed
    /// that assumption (only `single_entry`/`group_class` never being
    /// creatable via the admin API did). Proves the new partial unique
    /// indexes actually reject a second row of either kind.
    #[tokio::test]
    async fn v27_single_entry_unique_index_enforced() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let err = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('single_entry', 'Druhy', 'Second', 5.0)",
        )
        .execute(&pool)
        .await
        .expect_err("expected unique-index violation");
        let msg = format!("{err:?}").to_lowercase();
        assert!(
            msg.contains("unique") || msg.contains("constraint"),
            "expected unique-index error, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v27_group_class_unique_index_enforced() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("migrations");
        let err = sqlx::query(
            "INSERT INTO services (kind, name_sk, name_en, default_price)
             VALUES ('group_class', 'Druhy', 'Second', 5.0)",
        )
        .execute(&pool)
        .await
        .expect_err("expected unique-index violation");
        let msg = format!("{err:?}").to_lowercase();
        assert!(
            msg.contains("unique") || msg.contains("constraint"),
            "expected unique-index error, got: {msg}"
        );
    }

    #[tokio::test]
    async fn v27_is_idempotent_on_rerun() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.expect("first run");
        run_migrations(&pool).await.expect("second run");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'group_class'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "still exactly one group_class row after re-run");
    }

    /// #339 regression: same race as V16's, one migration later. V27's
    /// `UPDATE services SET kind = 'group_class' WHERE name_sk = 'Spinning'`
    /// also has no row-count guard — if the seeded Spinning row's Slovak
    /// name was renamed before V27 actually runs, the UPDATE silently
    /// matches zero rows and `run_migrations` used to report success
    /// anyway. This is the concrete failure mode issue #339 was filed for:
    /// `jobs/charger.rs`'s Spinning-price lookup would then `fetch_one` on
    /// `kind = 'group_class'`, get `RowNotFound`, and every subsequent
    /// 4-hour auto-charge tick would error out with no other signal.
    #[tokio::test]
    async fn v27_postcondition_fails_loudly_when_spinning_retag_matches_zero_rows() {
        let pool = pool_migrated_to(26).await;

        // Simulate the pre-deploy rename race: the seeded Spinning row no
        // longer carries the literal name_sk V27's UPDATE matches on.
        sqlx::query(
            "UPDATE services SET name_sk = 'Renamed Before Deploy' WHERE name_sk = 'Spinning'",
        )
        .execute(&pool)
        .await
        .unwrap();

        let result = run_migrations(&pool).await;
        let err = result.expect_err(
            "run_migrations must refuse to apply V27 when its Spinning retag matches zero rows",
        );
        let msg = format!("{err:#}");
        assert!(
            msg.contains("group_class") && msg.contains("zero rows"),
            "error should explain the V27 post-condition failure, got: {msg}"
        );
        assert!(
            msg.contains("339"),
            "error should reference issue #339, got: {msg}"
        );

        // V27 must NOT have been committed: schema_version stops at 26.
        let applied_max: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_version")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            applied_max, 26,
            "schema_version must not record V27 as applied"
        );

        // And the rebuild-table side effects must not have leaked out of
        // the rolled-back transaction either.
        let group_class_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE kind = 'group_class'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            group_class_count, 0,
            "the failed migration's table rebuild must have rolled back entirely"
        );

        // The user_active_pass VIEW (dropped + recreated by V27's rebuild)
        // must still exist — a rolled-back V27 must leave V26's state
        // fully intact, not half-torn-down.
        let view_exists: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='view' AND name='user_active_pass'",
        )
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert!(
            view_exists.is_some(),
            "user_active_pass view must survive a rolled-back V27 attempt"
        );
    }

    /// Simulates a genuine upgrade from V26: a pre-existing Spinning
    /// class-visit transaction AND an active monthly-pass transaction (so the
    /// `user_active_pass` view — dropped and recreated by V27's `services`
    /// rebuild — must still resolve correctly afterward) both survive the
    /// rebuild, and the Spinning row is retagged to `kind='group_class'`.
    #[tokio::test]
    async fn v27_preserves_rows_and_view_on_genuine_upgrade_from_v26() {
        // Apply 1..=26 the way run_migrations does.
        let pool = pool_migrated_to(26).await;

        // Pre-upgrade: Spinning still shares kind='generic', matching prod.
        let spinning_kind_before: String =
            sqlx::query_scalar("SELECT kind FROM services WHERE name_sk = 'Spinning'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            spinning_kind_before, "generic",
            "test setup: Spinning must still be kind='generic' before V27"
        );

        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v27-upgrade@x', 'U', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let spinning_id: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE name_sk = 'Spinning'")
                .fetch_one(&pool)
                .await
                .unwrap();
        let pass_svc_id: i64 =
            sqlx::query_scalar("SELECT id FROM services WHERE kind = 'monthly_pass'")
                .fetch_one(&pool)
                .await
                .unwrap();

        // A Spinning class-visit charge, pre-existing.
        let spinning_tx_id: i64 = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, service_id, amount, action)
             VALUES (?, ?, -5.0, 'charge') RETURNING id",
        )
        .bind(uid)
        .bind(spinning_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // An active monthly pass, pre-existing — exercises the
        // user_active_pass view (dropped + recreated by the V27 rebuild).
        sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -35.0, 'charge', date('now','+30 days'))",
        )
        .bind(uid)
        .bind(pass_svc_id)
        .execute(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        // Spinning row survives with the same id, retagged to group_class.
        let (kind_after, id_after): (String, i64) =
            sqlx::query_as("SELECT kind, id FROM services WHERE name_sk = 'Spinning'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(kind_after, "group_class");
        assert_eq!(id_after, spinning_id, "id must be preserved across rebuild");

        // The pre-existing Spinning transaction's FK still resolves to the
        // same (now-retagged) row.
        let linked_service_id: i64 =
            sqlx::query_scalar("SELECT service_id FROM transactions WHERE id = ?")
                .bind(spinning_tx_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(linked_service_id, spinning_id);

        // user_active_pass view still resolves the pre-existing active pass —
        // proves the DROP VIEW + recreate in V27 didn't corrupt it.
        let pass_rows: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM user_active_pass WHERE user_id = ?")
                .bind(uid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            pass_rows, 1,
            "user_active_pass view must survive the V27 rebuild"
        );

        // enforce_active_pass_invariant trigger still rejects a violating
        // insert — proves the DROP TRIGGER + recreate in V27 didn't corrupt it.
        let bad = sqlx::query(
            "INSERT INTO transactions (user_id, service_id, amount, action, valid_until)
             VALUES (?, ?, -5.0, 'charge', date('now','+30 days'))",
        )
        .bind(uid)
        .bind(spinning_id) // NOT the monthly_pass service — must be rejected
        .execute(&pool)
        .await;
        assert!(
            bad.is_err(),
            "enforce_active_pass_invariant trigger must survive the V27 rebuild"
        );
    }

    // V29 — dead center_name setting (#380) ---------------------------------

    /// Genuine upgrade from V28: the V1-seeded `center_name` row is present
    /// (as on prod), V29 removes it and leaves `bike_count` untouched.
    #[tokio::test]
    async fn v29_removes_center_name_and_keeps_bike_count() {
        let pool = pool_migrated_to(28).await;
        let before: Option<String> =
            sqlx::query_scalar("SELECT value FROM settings WHERE key = 'center_name'")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert_eq!(
            before.as_deref(),
            Some("Squash Centrum Smizany"),
            "test setup: V1 seeds center_name"
        );

        run_migrations(&pool).await.unwrap();

        let after: Option<String> =
            sqlx::query_scalar("SELECT value FROM settings WHERE key = 'center_name'")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert_eq!(after, None, "V29 must delete the center_name row");
        let bike_count: String =
            sqlx::query_scalar("SELECT value FROM settings WHERE key = 'bike_count'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(bike_count, "10", "V29 must not touch bike_count");
    }

    // V30 — instructors cleanup + Tue/Thu 18:30 (#381) ----------------------

    /// Genuine upgrade from V29 with PROD's instructor table (read
    /// 2026-10-12): 1 Stevo, 2 Vlada, 3-8 legacy/duplicate rows (7 inactive)
    /// and a live booking on the Tuesday class. After V30: only 1 "Stopa" and
    /// 2 "Vlada" remain, Tue/Thu run at 18:30, Mon/Wed stay at 18:00, every
    /// template keeps its instructor, and the booking is untouched.
    #[tokio::test]
    async fn v30_prod_shape_upgrade_keeps_stopa_and_vlada_and_moves_tue_thu() {
        let pool = pool_migrated_to(29).await;
        for (name, active) in [
            ("Stopa", 1),
            ("Mesacna", 1),
            ("Kredit", 1),
            ("Hotovost", 1),
            ("Marosh", 0),
            ("Vla\u{010f}a", 1),
        ] {
            sqlx::query("INSERT INTO instructors (name, active) VALUES (?, ?)")
                .bind(name)
                .bind(active)
                .execute(&pool)
                .await
                .unwrap();
        }
        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, role) VALUES ('v30@x', 'U', 'customer') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let booking_id: i64 = sqlx::query_scalar(
            "INSERT INTO bookings (template_id, date, user_id) VALUES (2, '2026-10-13', ?) RETURNING id",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        let instructors: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, name FROM instructors ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            instructors,
            vec![(1, "Stopa".to_string()), (2, "Vlada".to_string())],
            "only the two instructors teaching a class survive, id 1 renamed"
        );

        let templates: Vec<(i64, i64, String, Option<i64>)> = sqlx::query_as(
            "SELECT id, weekday, start_time, instructor_id FROM class_templates ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            templates,
            vec![
                (1, 0, "18:00".to_string(), Some(1)),
                (2, 1, "18:30".to_string(), Some(2)),
                (3, 2, "18:00".to_string(), Some(1)),
                (4, 3, "18:30".to_string(), Some(2)),
            ]
        );

        let booking: (i64, String) =
            sqlx::query_as("SELECT template_id, date FROM bookings WHERE id = ?")
                .bind(booking_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(booking, (2, "2026-10-13".to_string()));
    }

    /// Robustness on a dev/test DB: an instructor still referenced by ANY
    /// class template (even an inactive one) is never deleted — the FK on
    /// `class_templates.instructor_id` must stay satisfiable.
    #[tokio::test]
    async fn v30_keeps_instructors_referenced_by_inactive_templates() {
        let pool = pool_migrated_to(29).await;
        let iid: i64 =
            sqlx::query_scalar("INSERT INTO instructors (name) VALUES ('Old') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();
        sqlx::query(
            "INSERT INTO class_templates (weekday, start_time, instructor_id, capacity, active)
             VALUES (5, '09:00', ?, 10, 0)",
        )
        .bind(iid)
        .execute(&pool)
        .await
        .unwrap();
        let orphan: i64 =
            sqlx::query_scalar("INSERT INTO instructors (name) VALUES ('Orphan') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();

        run_migrations(&pool).await.unwrap();

        let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM instructors ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(
            ids.contains(&iid),
            "referenced (inactive class) instructor kept"
        );
        assert!(!ids.contains(&orphan), "unreferenced instructor deleted");
    }

    /// The V30 post-condition (#381) fails loudly — and V30 is NOT recorded
    /// — on a DB whose template ids do not follow the V6 layout (here:
    /// templates 2 and 4 are not Tuesday/Thursday), instead of silently
    /// leaving the Tue/Thu classes at 18:00. The whole V30 transaction rolls
    /// back, instructor rename + deletes included.
    #[tokio::test]
    async fn v30_postcondition_fails_loudly_when_tue_thu_ids_differ() {
        let pool = pool_migrated_to(29).await;
        sqlx::query("UPDATE class_templates SET weekday = 5 WHERE id IN (2, 4)")
            .execute(&pool)
            .await
            .unwrap();
        let orphan: i64 =
            sqlx::query_scalar("INSERT INTO instructors (name) VALUES ('Orphan') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();

        let err = run_migrations(&pool)
            .await
            .expect_err("V30 must refuse when templates 2/4 are not Tue/Thu");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("migration 30") && msg.contains("18:30"),
            "error should explain the V30 post-condition failure, got: {msg}"
        );

        let applied_max: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_version")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(applied_max, 29, "schema_version must not record V30");
        let name_1: String = sqlx::query_scalar("SELECT name FROM instructors WHERE id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(name_1, "Stevo", "V30's rename must have rolled back");
        let orphan_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM instructors WHERE id = ?")
            .bind(orphan)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(orphan_left, 1, "V30's deletes must have rolled back");
    }

    /// V31 (#382): the four new `bookings` columns exist, are NULL for a
    /// pre-existing row (purely additive), and `cancel_kind` only accepts
    /// the three documented values.
    #[tokio::test]
    async fn v31_adds_nullable_booking_columns_and_checks_cancel_kind() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let cols: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('bookings')")
                .fetch_all(&pool)
                .await
                .unwrap();
        for c in [
            "reminded_at",
            "cancelled_by",
            "cancel_kind",
            "refund_transaction_id",
        ] {
            assert!(
                cols.contains(&c.to_string()),
                "bookings missing {c}: {cols:?}"
            );
        }

        let uid: i64 =
            sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('v31@x','v') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();
        let bid: i64 = sqlx::query_scalar(
            "INSERT INTO bookings (template_id, date, user_id) VALUES (1, '2026-10-19', ?) RETURNING id",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();
        let row: (Option<String>, Option<i64>, Option<String>, Option<i64>) = sqlx::query_as(
            "SELECT reminded_at, cancelled_by, cancel_kind, refund_transaction_id \
             FROM bookings WHERE id = ?",
        )
        .bind(bid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row, (None, None, None, None));

        for ok in ["customer", "staff", "unsubscribe"] {
            sqlx::query("UPDATE bookings SET cancel_kind = ? WHERE id = ?")
                .bind(ok)
                .bind(bid)
                .execute(&pool)
                .await
                .unwrap_or_else(|e| panic!("cancel_kind {ok} must be accepted: {e}"));
        }
        let bad = sqlx::query("UPDATE bookings SET cancel_kind = 'robot' WHERE id = ?")
            .bind(bid)
            .execute(&pool)
            .await;
        assert!(
            bad.is_err(),
            "an unknown cancel_kind must violate the CHECK"
        );
    }

    /// V32 (#389): `bookings.guests` defaults to 0 for an existing row, only
    /// accepts 0..=4, and the guest-charge link table exists.
    #[tokio::test]
    async fn v32_adds_guests_column_and_guest_charge_table() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid: i64 =
            sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('v32@x','v') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();
        let bid: i64 = sqlx::query_scalar(
            "INSERT INTO bookings (template_id, date, user_id) VALUES (1, '2026-10-26', ?) RETURNING id",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();
        let guests: i64 = sqlx::query_scalar("SELECT guests FROM bookings WHERE id = ?")
            .bind(bid)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(guests, 0);
        for ok in [0, 1, 4] {
            sqlx::query("UPDATE bookings SET guests = ? WHERE id = ?")
                .bind(ok)
                .bind(bid)
                .execute(&pool)
                .await
                .unwrap_or_else(|e| panic!("guests {ok} must be accepted: {e}"));
        }
        for bad in [-1, 5] {
            let r = sqlx::query("UPDATE bookings SET guests = ? WHERE id = ?")
                .bind(bad)
                .bind(bid)
                .execute(&pool)
                .await;
            assert!(r.is_err(), "guests {bad} must violate the CHECK");
        }
        let cols: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info('booking_guest_charges')")
                .fetch_all(&pool)
                .await
                .unwrap();
        for c in [
            "booking_id",
            "transaction_id",
            "released_at",
            "refund_transaction_id",
        ] {
            assert!(cols.contains(&c.to_string()), "missing {c}: {cols:?}");
        }
    }

    /// V33 (#391): the freed-seat ack columns exist and start NULL.
    #[tokio::test]
    async fn v33_adds_freed_seen_columns() {
        let pool = create_memory_pool().await.unwrap();
        run_migrations(&pool).await.unwrap();
        let uid: i64 =
            sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('v33@x','v') RETURNING id")
                .fetch_one(&pool)
                .await
                .unwrap();
        let bid: i64 = sqlx::query_scalar(
            "INSERT INTO bookings (template_id, date, user_id) VALUES (1, '2026-12-01', ?) RETURNING id",
        )
        .bind(uid)
        .fetch_one(&pool)
        .await
        .unwrap();
        let (seen_at, seen_by): (Option<String>, Option<i64>) =
            sqlx::query_as("SELECT freed_seen_at, freed_seen_by FROM bookings WHERE id = ?")
                .bind(bid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!((seen_at, seen_by), (None, None));
    }
}
