export interface Category { id: number; name: string; color: string; budget_cents: number | null }
export type NewCategory = Omit<Category, "id">;
export type Kind = "expense" | "income";
export interface Transaction {
  id: number; date: string; amount_cents: number; kind: Kind;
  merchant: string; category_id: number | null; notes: string;
}
export type NewTransaction = Omit<Transaction, "id">;
export interface Recurring {
  id: number; merchant: string; amount_cents: number; category_id: number | null;
  day_of_month: number; active: boolean; last_generated: string | null;
}
export type NewRecurring = Pick<Recurring, "merchant" | "amount_cents" | "category_id" | "day_of_month">;
export interface ImportResult { imported: number; skipped_duplicates: number; skipped_invalid: number }
export interface StorageInfo { db_path: string; backups_dir: string; size_bytes: number }
