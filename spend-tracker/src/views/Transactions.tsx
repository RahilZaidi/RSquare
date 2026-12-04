import { useMemo, useState } from "react";
import type { Ctx } from "../App";
import type { Kind, Transaction } from "../types";
import { centsToInput, formatMoney, parseMoney, todayISO } from "../money";

interface FormState { date: string; amount: string; kind: Kind; merchant: string; category: string; notes: string }
const blank = (): FormState => ({ date: todayISO(), amount: "", kind: "expense", merchant: "", category: "", notes: "" });

export function Transactions({ ctx }: { ctx: Ctx }) {
  const [form, setForm] = useState<FormState>(blank());
  const [editing, setEditing] = useState<number | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [q, setQ] = useState("");
  const [catFilter, setCatFilter] = useState("");

  const catById = useMemo(() => new Map(ctx.cats.map((c) => [c.id, c])), [ctx.cats]);
  const shown = ctx.txs.filter((t) => {
    if (catFilter === "none" ? t.category_id !== null : catFilter && String(t.category_id) !== catFilter) return false;
    const needle = q.trim().toLowerCase();
    return !needle || t.merchant.toLowerCase().includes(needle) || t.notes.toLowerCase().includes(needle);
  });

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    const cents = parseMoney(form.amount);
    if (cents === null) return setFormError("Enter a valid amount, like 12.50");
    if (!form.date) return setFormError("Pick a date");
    setFormError(null);
    const payload = {
      date: form.date, amount_cents: cents, kind: form.kind, merchant: form.merchant.trim(),
      category_id: form.category ? Number(form.category) : null, notes: form.notes.trim(),
    };
    const ok = await ctx.run(() => (editing === null ? ctx.api.addTransaction(payload) : ctx.api.updateTransaction(editing, payload)));
    if (ok) { setForm({ ...blank(), date: form.date }); setEditing(null); }
  }

  function edit(t: Transaction) {
    setEditing(t.id);
    setForm({ date: t.date, amount: centsToInput(t.amount_cents), kind: t.kind, merchant: t.merchant, category: t.category_id === null ? "" : String(t.category_id), notes: t.notes });
    window.scrollTo({ top: 0, behavior: "smooth" });
  }

  return (
    <>
      <form className="card tx-form" onSubmit={submit}>
        <h3>{editing === null ? "Add transaction" : "Edit transaction"}</h3>
        <div className="form-row">
          <select value={form.kind} onChange={(e) => setForm({ ...form, kind: e.target.value as Kind })} aria-label="Type">
            <option value="expense">Expense</option>
            <option value="income">Income</option>
          </select>
          <input type="date" value={form.date} onChange={(e) => setForm({ ...form, date: e.target.value })} aria-label="Date" />
          <input placeholder="Amount" inputMode="decimal" value={form.amount} onChange={(e) => setForm({ ...form, amount: e.target.value })} aria-label="Amount" />
          <input placeholder="Merchant" value={form.merchant} onChange={(e) => setForm({ ...form, merchant: e.target.value })} aria-label="Merchant" />
          <select value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} aria-label="Category">
            <option value="">Uncategorized</option>
            {ctx.cats.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
        </div>
        <div className="form-row">
          <input className="grow" placeholder="Notes (optional)" value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} aria-label="Notes" />
          <button type="submit" className="primary">{editing === null ? "Add" : "Save"}</button>
          {editing !== null && <button type="button" onClick={() => { setEditing(null); setForm(blank()); setFormError(null); }}>Cancel</button>}
        </div>
        {formError && <p className="form-error">{formError}</p>}
      </form>

      <section className="card">
        <div className="filters">
          <input placeholder="Search merchant or notes" value={q} onChange={(e) => setQ(e.target.value)} />
          <select value={catFilter} onChange={(e) => setCatFilter(e.target.value)} aria-label="Filter by category">
            <option value="">All categories</option>
            <option value="none">Uncategorized</option>
            {ctx.cats.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <span className="count">{shown.length} of {ctx.txs.length}</span>
        </div>
        {shown.length === 0 ? <p className="empty">{ctx.txs.length === 0 ? "No transactions yet. Add your first one above." : "Nothing matches."}</p> : (
          <table>
            <thead><tr><th>Date</th><th>Merchant</th><th>Category</th><th className="num">Amount</th><th /></tr></thead>
            <tbody>
              {shown.map((t) => {
                const c = t.category_id === null ? undefined : catById.get(t.category_id);
                return (
                  <tr key={t.id}>
                    <td>{t.date}</td>
                    <td>{t.merchant || <em>—</em>}{t.notes && <small> · {t.notes}</small>}</td>
                    <td>{c ? <span className="chip" style={{ borderColor: c.color }}><i className="dot" style={{ background: c.color }} />{c.name}</span> : <small>Uncategorized</small>}</td>
                    <td className={"num " + (t.kind === "income" ? "pos" : "")}>{t.kind === "income" ? "+" : "−"}{formatMoney(t.amount_cents)}</td>
                    <td className="actions">
                      <button onClick={() => edit(t)}>Edit</button>
                      <button onClick={() => { if (confirm("Delete this transaction?")) ctx.run(() => ctx.api.deleteTransaction(t.id)); }}>Delete</button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </section>
    </>
  );
}
