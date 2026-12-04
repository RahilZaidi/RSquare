import type { Category, Transaction } from "./types";

const fmt = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" });
export const formatMoney = (cents: number) => fmt.format(cents / 100);

/** "12.34" / "$1,234.5" -> cents; null if not a valid non-negative amount. */
export function parseMoney(input: string): number | null {
  const s = input.replace(/[$,\s]/g, "");
  if (!/^\d*\.?\d{0,2}$/.test(s) || s === "" || s === ".") return null;
  return Math.round(parseFloat(s) * 100);
}
export const centsToInput = (c: number) => (c / 100).toFixed(2);

export const monthOf = (date: string) => date.slice(0, 7);

/**
 * Budget period a date belongs to, as a "YYYY-MM" key. With startDay 1 this is the calendar month.
 * With startDay 26, the period running 26 Nov – 25 Dec is keyed "…-12" (named after the month it ends in).
 */
export function periodKey(date: string, startDay: number): string {
  const month = monthOf(date);
  return startDay > 1 && Number(date.slice(8, 10)) >= startDay ? shiftMonth(month, 1) : month;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "December 2026", or "26 Nov – 25 Dec 2026" when the period doesn't start on the 1st. */
export function periodLabel(key: string, startDay: number): string {
  if (startDay <= 1) return monthLabel(key);
  const prev = shiftMonth(key, -1);
  const [py, pm] = prev.split("-").map(Number);
  const [y, m] = key.split("-").map(Number);
  return `${startDay} ${MONTHS[pm - 1]}${py !== y ? " " + py : ""} – ${startDay - 1} ${MONTHS[m - 1]} ${y}`;
}
export const todayISO = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
export const shiftMonth = (month: string, delta: number) => {
  const [y, m] = month.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
};
export const monthLabel = (month: string, long = true) => {
  const [y, m] = month.split("-").map(Number);
  return new Date(y, m - 1, 1).toLocaleString("en-US", { month: long ? "long" : "short", year: long ? "numeric" : undefined });
};

export interface CategoryRow { id: number | null; name: string; color: string; spent: number; budget: number | null }
export interface MonthSummary { spent: number; income: number; byCategory: CategoryRow[] }

export function summarize(txs: Transaction[], cats: Category[], month: string, startDay = 1): MonthSummary {
  let spent = 0, income = 0;
  const per = new Map<number | null, number>();
  for (const t of txs) {
    if (periodKey(t.date, startDay) !== month) continue;
    if (t.kind === "income") { income += t.amount_cents; continue; }
    spent += t.amount_cents;
    per.set(t.category_id, (per.get(t.category_id) ?? 0) + t.amount_cents);
  }
  const rows: CategoryRow[] = cats
    .map((c) => ({ id: c.id as number | null, name: c.name, color: c.color, spent: per.get(c.id) ?? 0, budget: c.budget_cents }))
    .filter((r) => r.spent > 0 || r.budget !== null);
  if (per.get(null)) rows.push({ id: null, name: "Uncategorized", color: "#a8b0b9", spent: per.get(null)!, budget: null });
  rows.sort((a, b) => b.spent - a.spent);
  return { spent, income, byCategory: rows };
}

export function monthlyTrend(txs: Transaction[], endMonth: string, startDay = 1, count = 6) {
  return Array.from({ length: count }, (_, i) => {
    const m = shiftMonth(endMonth, i - (count - 1));
    const spent = txs.filter((t) => t.kind === "expense" && periodKey(t.date, startDay) === m).reduce((a, t) => a + t.amount_cents, 0);
    return { month: monthLabel(m, false), spent: spent / 100 };
  });
}
