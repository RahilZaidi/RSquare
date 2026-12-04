//! Storage core for the spending tracker.
//!
//! Everything lives in a single SQLite file. Money is stored as integer cents
//! and dates as ISO `YYYY-MM-DD` text, so the file is easy to inspect with any
//! SQLite tool.

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("csv error: {0}")]
    Csv(#[from] csv::Error),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub color: String,
    /// Monthly budget in cents, if one is set.
    pub budget_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewCategory {
    pub name: String,
    pub color: String,
    pub budget_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transaction {
    pub id: i64,
    pub date: String,
    /// Always positive; `kind` says which direction the money moved.
    pub amount_cents: i64,
    /// "expense" or "income"
    pub kind: String,
    pub merchant: String,
    pub category_id: Option<i64>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTransaction {
    pub date: String,
    pub amount_cents: i64,
    pub kind: String,
    pub merchant: String,
    pub category_id: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Recurring {
    pub id: i64,
    pub merchant: String,
    pub amount_cents: i64,
    pub category_id: Option<i64>,
    pub day_of_month: u32,
    pub active: bool,
    /// Last month (`YYYY-MM`) that a transaction was generated for.
    pub last_generated: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewRecurring {
    pub merchant: String,
    pub amount_cents: i64,
    pub category_id: Option<i64>,
    pub day_of_month: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ImportResult {
    pub imported: usize,
    pub skipped_duplicates: usize,
    pub skipped_invalid: usize,
}

const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Groceries", "#4e9f6a"),
    ("Dining", "#e07a3f"),
    ("Transport", "#4a7fc1"),
    ("Housing", "#8c6bb1"),
    ("Utilities", "#c9a227"),
    ("Health", "#d1495b"),
    ("Entertainment", "#2a9d8f"),
    ("Shopping", "#b5679a"),
    ("Other", "#7d8793"),
];

pub struct Db {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Db {
    /// Opens (creating if needed) the database at `path` and runs migrations.
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let mut db = Db { conn, path: Some(path.to_path_buf()) };
        db.init()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Db> {
        let mut db = Db { conn: Connection::open_in_memory()?, path: None };
        db.init()?;
        Ok(db)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn init(&mut self) -> Result<()> {
        self.conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let version: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(
                "CREATE TABLE categories (
                     id INTEGER PRIMARY KEY,
                     name TEXT NOT NULL UNIQUE,
                     color TEXT NOT NULL DEFAULT '#7d8793',
                     budget_cents INTEGER
                 );
                 CREATE TABLE transactions (
                     id INTEGER PRIMARY KEY,
                     date TEXT NOT NULL,
                     amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
                     kind TEXT NOT NULL CHECK (kind IN ('expense','income')),
                     merchant TEXT NOT NULL DEFAULT '',
                     category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                     notes TEXT NOT NULL DEFAULT '',
                     created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE INDEX idx_tx_date ON transactions(date);
                 CREATE TABLE recurring (
                     id INTEGER PRIMARY KEY,
                     merchant TEXT NOT NULL,
                     amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
                     category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
                     day_of_month INTEGER NOT NULL CHECK (day_of_month BETWEEN 1 AND 31),
                     active INTEGER NOT NULL DEFAULT 1,
                     last_generated TEXT
                 );",
            )?;
            for (name, color) in DEFAULT_CATEGORIES {
                tx.execute("INSERT INTO categories (name, color) VALUES (?1, ?2)", params![name, color])?;
            }
            tx.execute_batch("PRAGMA user_version = 1;")?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(
                "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 PRAGMA user_version = 2;",
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    // ---------- settings ----------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- categories ----------

    pub fn list_categories(&self) -> Result<Vec<Category>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color, budget_cents FROM categories ORDER BY name COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| {
            Ok(Category { id: r.get(0)?, name: r.get(1)?, color: r.get(2)?, budget_cents: r.get(3)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn add_category(&self, c: &NewCategory) -> Result<Category> {
        let name = c.name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("category name is required".into()));
        }
        check_budget(c.budget_cents)?;
        self.conn.execute(
            "INSERT INTO categories (name, color, budget_cents) VALUES (?1, ?2, ?3)",
            params![name, c.color, c.budget_cents],
        )?;
        Ok(Category { id: self.conn.last_insert_rowid(), name: name.into(), color: c.color.clone(), budget_cents: c.budget_cents })
    }

    pub fn update_category(&self, id: i64, c: &NewCategory) -> Result<()> {
        let name = c.name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("category name is required".into()));
        }
        check_budget(c.budget_cents)?;
        let n = self.conn.execute(
            "UPDATE categories SET name = ?1, color = ?2, budget_cents = ?3 WHERE id = ?4",
            params![name, c.color, c.budget_cents, id],
        )?;
        not_found_if(n == 0, "category")
    }

    /// Deleting a category leaves its transactions in place, uncategorized.
    pub fn delete_category(&self, id: i64) -> Result<()> {
        let n = self.conn.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
        not_found_if(n == 0, "category")
    }

    // ---------- transactions ----------

    /// Lists transactions newest first, optionally limited to an inclusive date range.
    pub fn list_transactions(&self, from: Option<&str>, to: Option<&str>) -> Result<Vec<Transaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, date, amount_cents, kind, merchant, category_id, notes
             FROM transactions
             WHERE (?1 IS NULL OR date >= ?1) AND (?2 IS NULL OR date <= ?2)
             ORDER BY date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![from, to], row_to_tx)?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn add_transaction(&self, t: &NewTransaction) -> Result<Transaction> {
        validate_tx(t)?;
        self.conn.execute(
            "INSERT INTO transactions (date, amount_cents, kind, merchant, category_id, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![t.date, t.amount_cents, t.kind, t.merchant.trim(), t.category_id, t.notes],
        )?;
        Ok(Transaction {
            id: self.conn.last_insert_rowid(),
            date: t.date.clone(),
            amount_cents: t.amount_cents,
            kind: t.kind.clone(),
            merchant: t.merchant.trim().into(),
            category_id: t.category_id,
            notes: t.notes.clone(),
        })
    }

    pub fn update_transaction(&self, id: i64, t: &NewTransaction) -> Result<()> {
        validate_tx(t)?;
        let n = self.conn.execute(
            "UPDATE transactions SET date=?1, amount_cents=?2, kind=?3, merchant=?4, category_id=?5, notes=?6
             WHERE id=?7",
            params![t.date, t.amount_cents, t.kind, t.merchant.trim(), t.category_id, t.notes, id],
        )?;
        not_found_if(n == 0, "transaction")
    }

    pub fn delete_transaction(&self, id: i64) -> Result<()> {
        let n = self.conn.execute("DELETE FROM transactions WHERE id = ?1", params![id])?;
        not_found_if(n == 0, "transaction")
    }

    // ---------- recurring ----------

    pub fn list_recurring(&self) -> Result<Vec<Recurring>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, merchant, amount_cents, category_id, day_of_month, active, last_generated
             FROM recurring ORDER BY merchant COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Recurring {
                id: r.get(0)?,
                merchant: r.get(1)?,
                amount_cents: r.get(2)?,
                category_id: r.get(3)?,
                day_of_month: r.get(4)?,
                active: r.get::<_, i64>(5)? != 0,
                last_generated: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn add_recurring(&self, r: &NewRecurring) -> Result<i64> {
        if r.merchant.trim().is_empty() {
            return Err(Error::Invalid("name is required".into()));
        }
        if r.amount_cents < 0 || !(1..=31).contains(&r.day_of_month) {
            return Err(Error::Invalid("invalid amount or day of month".into()));
        }
        self.conn.execute(
            "INSERT INTO recurring (merchant, amount_cents, category_id, day_of_month) VALUES (?1,?2,?3,?4)",
            params![r.merchant.trim(), r.amount_cents, r.category_id, r.day_of_month],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn set_recurring_active(&self, id: i64, active: bool) -> Result<()> {
        let n = self.conn.execute("UPDATE recurring SET active=?1 WHERE id=?2", params![active as i64, id])?;
        not_found_if(n == 0, "recurring item")
    }

    pub fn delete_recurring(&self, id: i64) -> Result<()> {
        let n = self.conn.execute("DELETE FROM recurring WHERE id = ?1", params![id])?;
        not_found_if(n == 0, "recurring item")
    }

    /// Creates the missing monthly transactions for every active recurring item,
    /// up to and including `today`. Safe to call on every launch: each item
    /// remembers the last month it generated. Newly added items only start from
    /// the current month, so they never back-fill history. Returns how many
    /// transactions were created.
    pub fn apply_recurring(&mut self, today: NaiveDate) -> Result<usize> {
        let items = self.list_recurring()?;
        let this_month = (today.year(), today.month());
        let mut created = 0;
        let tx = self.conn.transaction()?;
        for item in items.iter().filter(|i| i.active) {
            let mut next = match &item.last_generated {
                Some(m) => next_month(parse_month(m)?),
                None => this_month,
            };
            let mut last = item.last_generated.clone();
            while next <= this_month {
                let date = clamped_date(next.0, next.1, item.day_of_month);
                if date <= today {
                    tx.execute(
                        "INSERT INTO transactions (date, amount_cents, kind, merchant, category_id, notes)
                         VALUES (?1, ?2, 'expense', ?3, ?4, 'Recurring')",
                        params![date.format("%Y-%m-%d").to_string(), item.amount_cents, item.merchant, item.category_id],
                    )?;
                    created += 1;
                    last = Some(format!("{:04}-{:02}", next.0, next.1));
                } else {
                    break; // due later this month
                }
                next = next_month(next);
            }
            if last != item.last_generated {
                tx.execute("UPDATE recurring SET last_generated=?1 WHERE id=?2", params![last, item.id])?;
            }
        }
        tx.commit()?;
        Ok(created)
    }

    // ---------- CSV import / export ----------

    /// Imports a bank-style CSV. Columns are detected by header name:
    /// a date column, a description/merchant/payee column, and either a single
    /// `amount` column or separate `debit`/`credit` columns. With a single amount
    /// column, `negative_is_expense` says which sign means money going out (most
    /// banks use negative). Rows that already exist (same date, amount, kind and
    /// merchant) are skipped, so re-importing a statement is safe.
    pub fn import_csv<R: std::io::Read>(&mut self, reader: R, negative_is_expense: bool) -> Result<ImportResult> {
        let mut rdr = csv::ReaderBuilder::new().flexible(true).trim(csv::Trim::All).from_reader(reader);
        let headers: Vec<String> = rdr.headers()?.iter().map(|h| h.to_lowercase()).collect();
        let find = |names: &[&str]| headers.iter().position(|h| names.iter().any(|n| h.contains(n)));
        let date_i = find(&["date"]).ok_or_else(|| Error::Invalid("CSV needs a 'date' column".into()))?;
        let desc_i = find(&["description", "merchant", "payee", "name", "memo"])
            .ok_or_else(|| Error::Invalid("CSV needs a description/merchant column".into()))?;
        let amount_i = headers.iter().position(|h| h == "amount" || h.starts_with("amount"));
        let debit_i = find(&["debit", "withdrawal"]);
        let credit_i = find(&["credit", "deposit"]);
        if amount_i.is_none() && debit_i.is_none() && credit_i.is_none() {
            return Err(Error::Invalid("CSV needs an 'amount' (or debit/credit) column".into()));
        }
        let cat_i = find(&["category"]);
        let categories = self.list_categories()?;

        let mut result = ImportResult::default();
        let tx = self.conn.transaction()?;
        for rec in rdr.records() {
            let rec = match rec {
                Ok(r) => r,
                Err(_) => {
                    result.skipped_invalid += 1;
                    continue;
                }
            };
            let date = rec.get(date_i).and_then(parse_flexible_date);
            let merchant = rec.get(desc_i).unwrap_or("").to_string();
            let parsed = if let Some(i) = amount_i {
                rec.get(i).and_then(parse_cents).map(|c| {
                    let is_expense = if negative_is_expense { c < 0 } else { c > 0 };
                    (c.abs(), if is_expense { "expense" } else { "income" })
                })
            } else {
                let debit = debit_i.and_then(|i| rec.get(i)).and_then(parse_cents).filter(|c| *c != 0);
                let credit = credit_i.and_then(|i| rec.get(i)).and_then(parse_cents).filter(|c| *c != 0);
                match (debit, credit) {
                    (Some(d), _) => Some((d.abs(), "expense")),
                    (None, Some(c)) => Some((c.abs(), "income")),
                    _ => None,
                }
            };
            let (Some(date), Some((cents, kind))) = (date, parsed) else {
                result.skipped_invalid += 1;
                continue;
            };
            let category_id = cat_i
                .and_then(|i| rec.get(i))
                .and_then(|n| categories.iter().find(|c| c.name.eq_ignore_ascii_case(n.trim())))
                .map(|c| c.id);
            let date = date.format("%Y-%m-%d").to_string();
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM transactions WHERE date=?1 AND amount_cents=?2 AND kind=?3 AND merchant=?4)",
                params![date, cents, kind, merchant],
                |r| r.get(0),
            )?;
            if exists {
                result.skipped_duplicates += 1;
                continue;
            }
            tx.execute(
                "INSERT INTO transactions (date, amount_cents, kind, merchant, category_id, notes) VALUES (?1,?2,?3,?4,?5,'')",
                params![date, cents, kind, merchant, category_id],
            )?;
            result.imported += 1;
        }
        tx.commit()?;
        Ok(result)
    }

    pub fn export_csv<W: std::io::Write>(&self, writer: W) -> Result<()> {
        let cats = self.list_categories()?;
        let mut w = csv::Writer::from_writer(writer);
        w.write_record(["date", "type", "amount", "merchant", "category", "notes"])?;
        for t in self.list_transactions(None, None)? {
            let cat = t
                .category_id
                .and_then(|id| cats.iter().find(|c| c.id == id))
                .map(|c| c.name.as_str())
                .unwrap_or("");
            w.write_record([
                t.date.as_str(),
                t.kind.as_str(),
                &format!("{}.{:02}", t.amount_cents / 100, t.amount_cents % 100),
                t.merchant.as_str(),
                cat,
                t.notes.as_str(),
            ])?;
        }
        w.flush()?;
        Ok(())
    }

    // ---------- backups ----------

    /// Writes a consistent, standalone copy of the database to `dest`
    /// (overwriting an existing file). Safe while the app is running.
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if dest.exists() {
            std::fs::remove_file(dest)?;
        }
        let dest = dest.to_str().ok_or_else(|| Error::Invalid("backup path is not valid UTF-8".into()))?;
        self.conn.execute("VACUUM INTO ?1", params![dest])?;
        Ok(())
    }

    /// Writes a dated backup (`spending-YYYY-MM-DD.db`) into `dir` unless one for
    /// `today` already exists, then deletes all but the newest `keep` backups.
    /// Returns the path written, if any.
    pub fn auto_backup(&self, dir: &Path, today: NaiveDate, keep: usize) -> Result<Option<PathBuf>> {
        std::fs::create_dir_all(dir)?;
        let target = dir.join(format!("spending-{}.db", today.format("%Y-%m-%d")));
        let wrote = if target.exists() {
            None
        } else {
            self.backup_to(&target)?;
            Some(target)
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("spending-") && n.ends_with(".db"))
            })
            .collect();
        files.sort();
        while files.len() > keep {
            let _ = std::fs::remove_file(files.remove(0));
        }
        Ok(wrote)
    }

    /// Copies this database into a new file, e.g. when the user moves it
    /// somewhere else (an iCloud folder, an external drive).
    pub fn copy_to_new_location(&self, dest: &Path) -> Result<Db> {
        if dest.exists() {
            return Err(Error::Invalid("a file already exists at that location".into()));
        }
        self.backup_to(dest)?;
        Db::open(dest)
    }

    pub fn integrity_ok(&self) -> Result<bool> {
        let r: Option<String> = self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).optional()?;
        Ok(r.as_deref() == Some("ok"))
    }
}

// ---------- helpers ----------

fn row_to_tx(r: &rusqlite::Row) -> rusqlite::Result<Transaction> {
    Ok(Transaction {
        id: r.get(0)?,
        date: r.get(1)?,
        amount_cents: r.get(2)?,
        kind: r.get(3)?,
        merchant: r.get(4)?,
        category_id: r.get(5)?,
        notes: r.get(6)?,
    })
}

fn validate_tx(t: &NewTransaction) -> Result<()> {
    if NaiveDate::parse_from_str(&t.date, "%Y-%m-%d").is_err() {
        return Err(Error::Invalid(format!("invalid date '{}'", t.date)));
    }
    if t.amount_cents < 0 {
        return Err(Error::Invalid("amount must not be negative".into()));
    }
    if t.kind != "expense" && t.kind != "income" {
        return Err(Error::Invalid("kind must be 'expense' or 'income'".into()));
    }
    Ok(())
}

fn check_budget(b: Option<i64>) -> Result<()> {
    match b {
        Some(v) if v < 0 => Err(Error::Invalid("budget must not be negative".into())),
        _ => Ok(()),
    }
}

fn not_found_if(missing: bool, what: &str) -> Result<()> {
    if missing {
        Err(Error::Invalid(format!("{what} not found")))
    } else {
        Ok(())
    }
}

fn parse_month(s: &str) -> Result<(i32, u32)> {
    let d = NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d")
        .map_err(|_| Error::Invalid(format!("bad month '{s}'")))?;
    Ok((d.year(), d.month()))
}

fn next_month((y, m): (i32, u32)) -> (i32, u32) {
    if m == 12 { (y + 1, 1) } else { (y, m + 1) }
}

/// The given day of the month, clamped to the month's last day (31 -> 28 in February).
fn clamped_date(year: i32, month: u32, day: u32) -> NaiveDate {
    let mut d = day;
    loop {
        if let Some(date) = NaiveDate::from_ymd_opt(year, month, d) {
            return date;
        }
        d -= 1;
    }
}

fn parse_flexible_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    ["%Y-%m-%d", "%m/%d/%Y", "%m/%d/%y", "%d-%b-%Y", "%Y/%m/%d", "%b %d, %Y"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

/// Parses "12.34", "-12.34", "$1,234.50", "(12.34)" into cents.
fn parse_cents(s: &str) -> Option<i64> {
    let mut s = s.trim().to_string();
    if s.is_empty() {
        return None;
    }
    let mut negative = false;
    if s.starts_with('(') && s.ends_with(')') {
        negative = true;
        s = s[1..s.len() - 1].to_string();
    }
    let cleaned: String = s.chars().filter(|c| !matches!(c, '$' | ',' | ' ' | '€' | '£')).collect();
    let cleaned = if let Some(rest) = cleaned.strip_prefix('-') {
        negative = true;
        rest.to_string()
    } else {
        cleaned.trim_start_matches('+').to_string()
    };
    let (whole, frac) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let w: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let mut f = frac.chars().take(2).collect::<String>();
    while f.len() < 2 {
        f.push('0');
    }
    let cents = w.checked_mul(100)?.checked_add(f.parse::<i64>().ok()?)?;
    Some(if negative { -cents } else { cents })
}

#[cfg(test)]
mod tests;
