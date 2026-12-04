import { useCallback, useEffect, useState } from "react";
import { apiPromise, type Api } from "./api";
import type { Category, Recurring, Transaction } from "./types";
import { Overview } from "./views/Overview";
import { Transactions } from "./views/Transactions";
import { Categories } from "./views/Categories";
import { RecurringView } from "./views/RecurringView";
import { DataView } from "./views/DataView";

const TABS = ["Overview", "Transactions", "Budgets", "Recurring", "Data"] as const;
type Tab = (typeof TABS)[number];

export interface Ctx {
  api: Api;
  cats: Category[];
  txs: Transaction[];
  recurring: Recurring[];
  reload: () => Promise<void>;
  run: (f: () => Promise<unknown>) => Promise<boolean>;
}

export default function App() {
  const [api, setApi] = useState<Api | null>(null);
  const [cats, setCats] = useState<Category[]>([]);
  const [txs, setTxs] = useState<Transaction[]>([]);
  const [recurring, setRecurring] = useState<Recurring[]>([]);
  const [tab, setTab] = useState<Tab>("Overview");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => { apiPromise.then(setApi); }, []);

  const reload = useCallback(async () => {
    if (!api) return;
    const [c, t, r] = await Promise.all([api.listCategories(), api.listTransactions(), api.listRecurring()]);
    setCats(c); setTxs(t); setRecurring(r);
  }, [api]);

  useEffect(() => { reload().catch((e) => setError(String(e))); }, [reload]);

  /** Runs a mutation, refreshes data, and surfaces any error. Returns true on success. */
  const run = useCallback(async (f: () => Promise<unknown>) => {
    try { setError(null); await f(); await reload(); return true; }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); return false; }
  }, [reload]);

  if (!api) return <div className="loading">Loading…</div>;
  const ctx: Ctx = { api, cats, txs, recurring, reload, run };

  return (
    <div className="app">
      <header>
        <h1>Spend Tracker</h1>
        <nav>
          {TABS.map((t) => (
            <button key={t} className={t === tab ? "tab active" : "tab"} onClick={() => setTab(t)}>{t}</button>
          ))}
        </nav>
      </header>
      {error && <div className="error" role="alert">{error} <button onClick={() => setError(null)}>×</button></div>}
      <main>
        {tab === "Overview" && <Overview ctx={ctx} />}
        {tab === "Transactions" && <Transactions ctx={ctx} />}
        {tab === "Budgets" && <Categories ctx={ctx} />}
        {tab === "Recurring" && <RecurringView ctx={ctx} />}
        {tab === "Data" && <DataView ctx={ctx} setError={setError} />}
      </main>
    </div>
  );
}
