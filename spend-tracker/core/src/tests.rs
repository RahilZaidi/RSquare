use super::*;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn tx(date: &str, cents: i64, kind: &str, merchant: &str) -> NewTransaction {
    NewTransaction {
        date: date.into(),
        amount_cents: cents,
        kind: kind.into(),
        merchant: merchant.into(),
        category_id: None,
        notes: String::new(),
    }
}

#[test]
fn seeds_default_categories_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let n = Db::open(&path).unwrap().list_categories().unwrap().len();
    assert_eq!(n, DEFAULT_CATEGORIES.len());
    // reopening must not re-run the migration
    assert_eq!(Db::open(&path).unwrap().list_categories().unwrap().len(), n);
}

#[test]
fn data_persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    Db::open(&path).unwrap().add_transaction(&tx("2026-01-05", 1234, "expense", "Cafe")).unwrap();
    let all = Db::open(&path).unwrap().list_transactions(None, None).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].amount_cents, 1234);
}

#[test]
fn transaction_crud_and_range_filter() {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_transaction(&tx("2026-01-05", 500, "expense", "A")).unwrap();
    db.add_transaction(&tx("2026-02-10", 700, "income", "B")).unwrap();
    assert_eq!(db.list_transactions(Some("2026-02-01"), Some("2026-02-28")).unwrap().len(), 1);
    db.update_transaction(a.id, &tx("2026-01-06", 900, "expense", "A2")).unwrap();
    let all = db.list_transactions(None, None).unwrap();
    assert_eq!(all[1].merchant, "A2");
    db.delete_transaction(a.id).unwrap();
    assert_eq!(db.list_transactions(None, None).unwrap().len(), 1);
    assert!(db.delete_transaction(a.id).is_err());
}

#[test]
fn rejects_invalid_transactions() {
    let db = Db::open_in_memory().unwrap();
    assert!(db.add_transaction(&tx("not-a-date", 100, "expense", "x")).is_err());
    assert!(db.add_transaction(&tx("2026-01-01", -5, "expense", "x")).is_err());
    assert!(db.add_transaction(&tx("2026-01-01", 5, "bogus", "x")).is_err());
}

#[test]
fn deleting_category_keeps_transactions() {
    let db = Db::open_in_memory().unwrap();
    let cat = db.list_categories().unwrap()[0].clone();
    let mut t = tx("2026-01-01", 100, "expense", "x");
    t.category_id = Some(cat.id);
    db.add_transaction(&t).unwrap();
    db.delete_category(cat.id).unwrap();
    let all = db.list_transactions(None, None).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].category_id, None);
}

#[test]
fn category_budget_and_duplicate_names() {
    let db = Db::open_in_memory().unwrap();
    let c = db.add_category(&NewCategory { name: "Pets".into(), color: "#fff".into(), budget_cents: Some(5000) }).unwrap();
    assert_eq!(c.budget_cents, Some(5000));
    assert!(db.add_category(&NewCategory { name: "Pets".into(), color: "#fff".into(), budget_cents: None }).is_err());
    assert!(db.add_category(&NewCategory { name: "  ".into(), color: "#fff".into(), budget_cents: None }).is_err());
}

#[test]
fn recurring_generates_each_month_once() {
    let mut db = Db::open_in_memory().unwrap();
    db.add_recurring(&NewRecurring { merchant: "Rent".into(), amount_cents: 100000, category_id: None, day_of_month: 1 }).unwrap();
    assert_eq!(db.apply_recurring(d("2026-03-15")).unwrap(), 1); // no history backfill
    assert_eq!(db.apply_recurring(d("2026-03-20")).unwrap(), 0); // idempotent
    assert_eq!(db.apply_recurring(d("2026-06-02")).unwrap(), 3); // Apr, May, Jun catch-up
    let dates: Vec<_> = db.list_transactions(None, None).unwrap().into_iter().map(|t| t.date).collect();
    assert_eq!(dates, ["2026-06-01", "2026-05-01", "2026-04-01", "2026-03-01"]);
}

#[test]
fn recurring_waits_until_due_day_and_clamps_short_months() {
    let mut db = Db::open_in_memory().unwrap();
    db.add_recurring(&NewRecurring { merchant: "Gym".into(), amount_cents: 3000, category_id: None, day_of_month: 31 }).unwrap();
    assert_eq!(db.apply_recurring(d("2026-02-10")).unwrap(), 0); // due Feb 28, not yet
    assert_eq!(db.apply_recurring(d("2026-02-28")).unwrap(), 1);
    assert_eq!(db.list_transactions(None, None).unwrap()[0].date, "2026-02-28");
}

#[test]
fn inactive_recurring_is_skipped() {
    let mut db = Db::open_in_memory().unwrap();
    let id = db.add_recurring(&NewRecurring { merchant: "X".into(), amount_cents: 1, category_id: None, day_of_month: 1 }).unwrap();
    db.set_recurring_active(id, false).unwrap();
    assert_eq!(db.apply_recurring(d("2026-03-15")).unwrap(), 0);
}

#[test]
fn parses_money() {
    assert_eq!(parse_cents("12.34"), Some(1234));
    assert_eq!(parse_cents("-12.3"), Some(-1230));
    assert_eq!(parse_cents("$1,234.50"), Some(123450));
    assert_eq!(parse_cents("(5.00)"), Some(-500));
    assert_eq!(parse_cents("7"), Some(700));
    assert_eq!(parse_cents(""), None);
    assert_eq!(parse_cents("abc"), None);
}

#[test]
fn imports_single_amount_column_and_dedupes() {
    let mut db = Db::open_in_memory().unwrap();
    let csv = "Date,Description,Amount\n01/05/2026,Coffee Shop,-4.50\n01/06/2026,Paycheck,2000.00\nbad,Oops,1\n";
    let r = db.import_csv(csv.as_bytes(), true).unwrap();
    assert_eq!(r, ImportResult { imported: 2, skipped_duplicates: 0, skipped_invalid: 1 });
    let r2 = db.import_csv(csv.as_bytes(), true).unwrap();
    assert_eq!(r2, ImportResult { imported: 0, skipped_duplicates: 2, skipped_invalid: 1 });
    let all = db.list_transactions(None, None).unwrap();
    let coffee = all.iter().find(|t| t.merchant == "Coffee Shop").unwrap();
    assert_eq!((coffee.kind.as_str(), coffee.amount_cents), ("expense", 450));
    assert_eq!(all.iter().find(|t| t.merchant == "Paycheck").unwrap().kind, "income");
}

#[test]
fn import_sign_convention_flag_and_debit_credit_columns() {
    let mut db = Db::open_in_memory().unwrap();
    // card-style export where purchases are positive
    db.import_csv("Date,Merchant,Amount\n2026-01-05,Store,10.00\n".as_bytes(), false).unwrap();
    assert_eq!(db.list_transactions(None, None).unwrap()[0].kind, "expense");
    let mut db2 = Db::open_in_memory().unwrap();
    let csv = "Posting Date,Payee,Debit,Credit\n2026-01-05,Shop,12.00,\n2026-01-06,Refund,,3.00\n";
    assert_eq!(db2.import_csv(csv.as_bytes(), true).unwrap().imported, 2);
    let kinds: Vec<_> = db2.list_transactions(None, None).unwrap().into_iter().map(|t| t.kind).collect();
    assert_eq!(kinds, ["income", "expense"]);
}

#[test]
fn import_matches_category_names_and_rejects_bad_headers() {
    let mut db = Db::open_in_memory().unwrap();
    db.import_csv("date,description,amount,category\n2026-01-05,Mart,-9.99,groceries\n".as_bytes(), true).unwrap();
    let groceries = db.list_categories().unwrap().into_iter().find(|c| c.name == "Groceries").unwrap();
    assert_eq!(db.list_transactions(None, None).unwrap()[0].category_id, Some(groceries.id));
    assert!(db.import_csv("foo,bar\n1,2\n".as_bytes(), true).is_err());
}

#[test]
fn export_round_trips_through_import() {
    let db = Db::open_in_memory().unwrap();
    db.add_transaction(&tx("2026-01-05", 1234, "expense", "Cafe, \"Main St\"")).unwrap();
    let mut buf = Vec::new();
    db.export_csv(&mut buf).unwrap();
    let text = String::from_utf8(buf.clone()).unwrap();
    assert!(text.starts_with("date,type,amount,merchant,category,notes"));
    assert!(text.contains("12.34"));
    // exported file has positive amounts plus a type column, so use the credit/debit-free path:
    let mut db2 = Db::open_in_memory().unwrap();
    let r = db2.import_csv(buf.as_slice(), false).unwrap();
    assert_eq!(r.imported, 1);
    assert_eq!(db2.list_transactions(None, None).unwrap()[0].merchant, "Cafe, \"Main St\"");
}

#[test]
fn backup_is_a_complete_openable_copy() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("live.db")).unwrap();
    db.add_transaction(&tx("2026-01-05", 100, "expense", "x")).unwrap();
    let dest = dir.path().join("sub/backup.db");
    db.backup_to(&dest).unwrap();
    let copy = Db::open(&dest).unwrap();
    assert_eq!(copy.list_transactions(None, None).unwrap().len(), 1);
    assert!(copy.integrity_ok().unwrap());
    db.backup_to(&dest).unwrap(); // overwriting works
}

#[test]
fn auto_backup_is_daily_and_prunes() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("live.db")).unwrap();
    let bdir = dir.path().join("backups");
    assert!(db.auto_backup(&bdir, d("2026-01-01"), 2).unwrap().is_some());
    assert!(db.auto_backup(&bdir, d("2026-01-01"), 2).unwrap().is_none());
    db.auto_backup(&bdir, d("2026-01-02"), 2).unwrap();
    db.auto_backup(&bdir, d("2026-01-03"), 2).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(&bdir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["spending-2026-01-02.db", "spending-2026-01-03.db"]);
}

#[test]
fn copy_to_new_location_refuses_to_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("live.db")).unwrap();
    db.add_transaction(&tx("2026-01-05", 100, "expense", "x")).unwrap();
    let dest = dir.path().join("moved.db");
    let moved = db.copy_to_new_location(&dest).unwrap();
    assert_eq!(moved.list_transactions(None, None).unwrap().len(), 1);
    assert!(db.copy_to_new_location(&dest).is_err());
}

#[test]
fn settings_round_trip_and_survive_backup() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("a.db")).unwrap();
    assert_eq!(db.get_setting("budget_start_day").unwrap(), None);
    db.set_setting("budget_start_day", "26").unwrap();
    db.set_setting("budget_start_day", "27").unwrap();
    assert_eq!(db.get_setting("budget_start_day").unwrap().as_deref(), Some("27"));
    db.backup_to(&dir.path().join("b.db")).unwrap();
    assert_eq!(Db::open(&dir.path().join("b.db")).unwrap().get_setting("budget_start_day").unwrap().as_deref(), Some("27"));
}
