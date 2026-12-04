use serde::{Deserialize, Serialize};
use spend_core::{
    Category, Db, Error, ImportResult, NewCategory, NewRecurring, NewTransaction, Recurring, Result, Transaction,
};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Manager, State};

const BACKUPS_KEPT: usize = 14;

struct AppState {
    db: Mutex<Db>,
    config_file: PathBuf,
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    db_path: Option<PathBuf>,
}

#[derive(Serialize)]
struct StorageInfo {
    db_path: String,
    backups_dir: String,
    size_bytes: u64,
}

fn backups_dir(db_path: &Path) -> PathBuf {
    db_path.parent().unwrap_or(Path::new(".")).join("backups")
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn lock<'a>(s: &'a State<AppState>) -> Result<std::sync::MutexGuard<'a, Db>> {
    s.db.lock().map_err(|_| Error::Invalid("database lock poisoned".into()))
}

// ---- settings ----
#[tauri::command]
fn get_setting(s: State<AppState>, key: String) -> Result<Option<String>> {
    lock(&s)?.get_setting(&key)
}
#[tauri::command]
fn set_setting(s: State<AppState>, key: String, value: String) -> Result<()> {
    lock(&s)?.set_setting(&key, &value)
}

// ---- categories ----
#[tauri::command]
fn list_categories(s: State<AppState>) -> Result<Vec<Category>> {
    lock(&s)?.list_categories()
}
#[tauri::command]
fn add_category(s: State<AppState>, category: NewCategory) -> Result<Category> {
    lock(&s)?.add_category(&category)
}
#[tauri::command]
fn update_category(s: State<AppState>, id: i64, category: NewCategory) -> Result<()> {
    lock(&s)?.update_category(id, &category)
}
#[tauri::command]
fn delete_category(s: State<AppState>, id: i64) -> Result<()> {
    lock(&s)?.delete_category(id)
}

// ---- transactions ----
#[tauri::command]
fn list_transactions(s: State<AppState>, from: Option<String>, to: Option<String>) -> Result<Vec<Transaction>> {
    lock(&s)?.list_transactions(from.as_deref(), to.as_deref())
}
#[tauri::command]
fn add_transaction(s: State<AppState>, transaction: NewTransaction) -> Result<Transaction> {
    lock(&s)?.add_transaction(&transaction)
}
#[tauri::command]
fn update_transaction(s: State<AppState>, id: i64, transaction: NewTransaction) -> Result<()> {
    lock(&s)?.update_transaction(id, &transaction)
}
#[tauri::command]
fn delete_transaction(s: State<AppState>, id: i64) -> Result<()> {
    lock(&s)?.delete_transaction(id)
}

// ---- recurring ----
#[tauri::command]
fn list_recurring(s: State<AppState>) -> Result<Vec<Recurring>> {
    lock(&s)?.list_recurring()
}
#[tauri::command]
fn add_recurring(s: State<AppState>, recurring: NewRecurring) -> Result<i64> {
    let mut db = lock(&s)?;
    let id = db.add_recurring(&recurring)?;
    db.apply_recurring(today())?; // create this month's entry right away if it's already due
    Ok(id)
}
#[tauri::command]
fn set_recurring_active(s: State<AppState>, id: i64, active: bool) -> Result<()> {
    lock(&s)?.set_recurring_active(id, active)
}
#[tauri::command]
fn delete_recurring(s: State<AppState>, id: i64) -> Result<()> {
    lock(&s)?.delete_recurring(id)
}

// ---- files, backups, storage ----
#[tauri::command]
fn import_csv(s: State<AppState>, path: String, negative_is_expense: bool) -> Result<ImportResult> {
    let file = std::fs::File::open(path)?;
    lock(&s)?.import_csv(file, negative_is_expense)
}
#[tauri::command]
fn export_csv(s: State<AppState>, path: String) -> Result<()> {
    let file = std::fs::File::create(path)?;
    lock(&s)?.export_csv(file)
}
#[tauri::command]
fn backup_to(s: State<AppState>, path: String) -> Result<()> {
    lock(&s)?.backup_to(Path::new(&path))
}
#[tauri::command]
fn storage_info(s: State<AppState>) -> Result<StorageInfo> {
    let db = lock(&s)?;
    let path = db.path().map(Path::to_path_buf).unwrap_or_default();
    Ok(StorageInfo {
        db_path: path.display().to_string(),
        backups_dir: backups_dir(&path).display().to_string(),
        size_bytes: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
    })
}
/// Copies the database to `path` and switches to it. The old file is left untouched.
#[tauri::command]
fn move_database(s: State<AppState>, path: String) -> Result<StorageInfo> {
    let dest = PathBuf::from(path);
    let mut guard = lock(&s)?;
    let moved = guard.copy_to_new_location(&dest)?;
    let cfg = Config { db_path: Some(dest.clone()) };
    std::fs::write(&s.config_file, serde_json::to_vec_pretty(&cfg).unwrap_or_default())?;
    *guard = moved;
    Ok(StorageInfo {
        db_path: dest.display().to_string(),
        backups_dir: backups_dir(&dest).display().to_string(),
        size_bytes: std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
    })
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            let config_file = config_dir.join("config.json");
            let config: Config = std::fs::read(&config_file)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            let db_path = match config.db_path {
                Some(p) => p,
                None => app.path().app_data_dir()?.join("spending.db"),
            };
            let mut db = Db::open(&db_path)?;
            db.apply_recurring(today())?;
            // Best effort: a failed backup must never stop the app from starting.
            if let Err(e) = db.auto_backup(&backups_dir(&db_path), today(), BACKUPS_KEPT) {
                eprintln!("auto-backup failed: {e}");
            }
            app.manage(AppState { db: Mutex::new(db), config_file });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_setting,
            set_setting,
            list_categories,
            add_category,
            update_category,
            delete_category,
            list_transactions,
            add_transaction,
            update_transaction,
            delete_transaction,
            list_recurring,
            add_recurring,
            set_recurring_active,
            delete_recurring,
            import_csv,
            export_csv,
            backup_to,
            storage_info,
            move_database,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spend Tracker");
}
