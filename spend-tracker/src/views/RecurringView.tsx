import { useState } from "react";
import type { Ctx } from "../App";
import { formatMoney, parseMoney } from "../money";

export function RecurringView({ ctx }: { ctx: Ctx }) {
  const [merchant, setMerchant] = useState("");
  const [amount, setAmount] = useState("");
  const [day, setDay] = useState("1");
  const [category, setCategory] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const catName = (id: number | null) => ctx.cats.find((c) => c.id === id)?.name ?? "Uncategorized";

  async function add(e: React.FormEvent) {
    e.preventDefault();
    const cents = parseMoney(amount);
    const d = Number(day);
    if (!merchant.trim()) return setErr("Enter a name");
    if (cents === null) return setErr("Enter a valid amount");
    if (!Number.isInteger(d) || d < 1 || d > 31) return setErr("Day must be 1–31");
    setErr(null);
    const ok = await ctx.run(() => ctx.api.addRecurring({ merchant, amount_cents: cents, category_id: category ? Number(category) : null, day_of_month: d }));
    if (ok) { setMerchant(""); setAmount(""); }
  }

  return (
    <section className="card">
      <h3>Recurring monthly expenses</h3>
      <p className="hint">Entries are added automatically each month when the app opens (on the due day, or the last day of shorter months).</p>
      {ctx.recurring.length === 0 ? <p className="empty">Nothing recurring yet.</p> : (
        <table>
          <thead><tr><th>Name</th><th>Category</th><th>Day</th><th className="num">Amount</th><th /></tr></thead>
          <tbody>
            {ctx.recurring.map((r) => (
              <tr key={r.id} className={r.active ? "" : "inactive"}>
                <td>{r.merchant}</td><td>{catName(r.category_id)}</td><td>{r.day_of_month}</td>
                <td className="num">{formatMoney(r.amount_cents)}</td>
                <td className="actions">
                  <button onClick={() => ctx.run(() => ctx.api.setRecurringActive(r.id, !r.active))}>{r.active ? "Pause" : "Resume"}</button>
                  <button onClick={() => { if (confirm(`Delete "${r.merchant}"? Past transactions are kept.`)) ctx.run(() => ctx.api.deleteRecurring(r.id)); }}>Delete</button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <form className="form-row add-cat" onSubmit={add}>
        <input placeholder="Name (e.g. Rent)" value={merchant} onChange={(e) => setMerchant(e.target.value)} aria-label="Name" />
        <input placeholder="Amount" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} aria-label="Amount" />
        <input type="number" min={1} max={31} value={day} onChange={(e) => setDay(e.target.value)} aria-label="Day of month" style={{ width: 70 }} />
        <select value={category} onChange={(e) => setCategory(e.target.value)} aria-label="Category">
          <option value="">Uncategorized</option>
          {ctx.cats.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <button className="primary" type="submit">Add</button>
      </form>
      {err && <p className="form-error">{err}</p>}
    </section>
  );
}
