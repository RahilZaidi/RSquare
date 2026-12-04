import type {
  Category, ImportResult, NewCategory, NewRecurring, NewTransaction, Recurring, StorageInfo, Transaction,
} from "./types";

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface Api {
  getSetting(key: string): Promise<string | null>;
  setSetting(key: string, value: string): Promise<void>;
  listCategories(): Promise<Category[]>;
  addCategory(c: NewCategory): Promise<Category>;
  updateCategory(id: number, c: NewCategory): Promise<void>;
  deleteCategory(id: number): Promise<void>;
  listTransactions(): Promise<Transaction[]>;
  addTransaction(t: NewTransaction): Promise<Transaction>;
  updateTransaction(id: number, t: NewTransaction): Promise<void>;
  deleteTransaction(id: number): Promise<void>;
  listRecurring(): Promise<Recurring[]>;
  addRecurring(r: NewRecurring): Promise<void>;
  setRecurringActive(id: number, active: boolean): Promise<void>;
  deleteRecurring(id: number): Promise<void>;
  importCsv(path: string, negativeIsExpense: boolean): Promise<ImportResult>;
  exportCsv(path: string): Promise<void>;
  backupTo(path: string): Promise<void>;
  storageInfo(): Promise<StorageInfo>;
  moveDatabase(path: string): Promise<StorageInfo>;
}

async function desktopApi(): Promise<Api> {
  const { invoke } = await import("@tauri-apps/api/core");
  return {
    getSetting: (key) => invoke("get_setting", { key }),
    setSetting: (key, value) => invoke("set_setting", { key, value }),
    listCategories: () => invoke("list_categories"),
    addCategory: (category) => invoke("add_category", { category }),
    updateCategory: (id, category) => invoke("update_category", { id, category }),
    deleteCategory: (id) => invoke("delete_category", { id }),
    listTransactions: () => invoke("list_transactions", { from: null, to: null }),
    addTransaction: (transaction) => invoke("add_transaction", { transaction }),
    updateTransaction: (id, transaction) => invoke("update_transaction", { id, transaction }),
    deleteTransaction: (id) => invoke("delete_transaction", { id }),
    listRecurring: () => invoke("list_recurring"),
    addRecurring: (recurring) => invoke("add_recurring", { recurring }),
    setRecurringActive: (id, active) => invoke("set_recurring_active", { id, active }),
    deleteRecurring: (id) => invoke("delete_recurring", { id }),
    importCsv: (path, negativeIsExpense) => invoke("import_csv", { path, negativeIsExpense }),
    exportCsv: (path) => invoke("export_csv", { path }),
    backupTo: (path) => invoke("backup_to", { path }),
    storageInfo: () => invoke("storage_info"),
    moveDatabase: (path) => invoke("move_database", { path }),
  };
}

/** Browser-only demo backend (localStorage) so the UI can be tried without the desktop app. */
function demoApi(): Api {
  const KEY = "spend-tracker-demo";
  interface Store { cats: Category[]; txs: Transaction[]; rec: Recurring[]; next: number }
  const load = (): Store => {
    const raw = localStorage.getItem(KEY);
    if (raw) return JSON.parse(raw);
    const colors = ["#4e9f6a", "#e07a3f", "#4a7fc1", "#8c6bb1", "#c9a227", "#d1495b", "#2a9d8f", "#b5679a", "#7d8793"];
    const names = ["Groceries", "Dining", "Transport", "Housing", "Utilities", "Health", "Entertainment", "Shopping", "Other"];
    return { cats: names.map((name, i) => ({ id: i + 1, name, color: colors[i], budget_cents: null })), txs: [], rec: [], next: 100 };
  };
  const save = (s: Store) => localStorage.setItem(KEY, JSON.stringify(s));
  const mutate = <T,>(f: (s: Store) => T): Promise<T> => { const s = load(); const r = f(s); save(s); return Promise.resolve(r); };
  const unsupported = () => Promise.reject(new Error("Not available in the browser demo. Use the desktop app."));
  return {
    getSetting: (key) => Promise.resolve(localStorage.getItem(KEY + ":" + key)),
    setSetting: (key, value) => Promise.resolve(void localStorage.setItem(KEY + ":" + key, value)),
    listCategories: () => Promise.resolve(load().cats.sort((a, b) => a.name.localeCompare(b.name))),
    addCategory: (c) => mutate((s) => { const n = { ...c, id: s.next++ }; s.cats.push(n); return n; }),
    updateCategory: (id, c) => mutate((s) => { s.cats = s.cats.map((x) => (x.id === id ? { ...c, id } : x)); }),
    deleteCategory: (id) => mutate((s) => {
      s.cats = s.cats.filter((c) => c.id !== id);
      s.txs = s.txs.map((t) => (t.category_id === id ? { ...t, category_id: null } : t));
    }),
    listTransactions: () => Promise.resolve(load().txs.sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id)),
    addTransaction: (t) => mutate((s) => { const n = { ...t, id: s.next++ }; s.txs.push(n); return n; }),
    updateTransaction: (id, t) => mutate((s) => { s.txs = s.txs.map((x) => (x.id === id ? { ...t, id } : x)); }),
    deleteTransaction: (id) => mutate((s) => { s.txs = s.txs.filter((t) => t.id !== id); }),
    listRecurring: () => Promise.resolve(load().rec),
    addRecurring: (r) => mutate((s) => { s.rec.push({ ...r, id: s.next++, active: true, last_generated: null }); }),
    setRecurringActive: (id, active) => mutate((s) => { s.rec = s.rec.map((r) => (r.id === id ? { ...r, active } : r)); }),
    deleteRecurring: (id) => mutate((s) => { s.rec = s.rec.filter((r) => r.id !== id); }),
    importCsv: unsupported, exportCsv: unsupported, backupTo: unsupported, moveDatabase: unsupported,
    storageInfo: () => Promise.resolve({ db_path: "browser localStorage (demo)", backups_dir: "-", size_bytes: 0 }),
  };
}

export const apiPromise: Promise<Api> = isDesktop ? desktopApi() : Promise.resolve(demoApi());
