import { useState } from "react";
import type { Ctx } from "../App";
import { centsToInput, parseMoney } from "../money";

export function Categories({ ctx }: { ctx: Ctx }) {
  const [name, setName] = useState("");
  const [color, setColor] = useState("#4a7fc1");

  return (
    <>
    <section className="card">
      <h3>Budget month</h3>
      <label className="check">
        My budget month starts on day
        <select value={ctx.startDay} onChange={(e) => ctx.setStartDay(Number(e.target.value))} aria-label="Budget month start day">
          {Array.from({ length: 28 }, (_, i) => i + 1).map((d) => <option key={d} value={d}>{d}</option>)}
        </select>
      </label>
      <p className="hint">{ctx.startDay === 1 ? "Budgets follow calendar months." : `Budgets run from the ${ctx.startDay}th to the ${ctx.startDay - 1}th. A period is named after the month it ends in.`} Applies to the Overview and budget progress; your data isn’t changed.</p>
    </section>
    <section className="card">
      <h3>Categories &amp; monthly budgets</h3>
      <table>
        <thead><tr><th>Category</th><th>Monthly budget</th><th /></tr></thead>
        <tbody>
          {ctx.cats.map((c) => (
            <tr key={c.id}>
              <td><i className="dot" style={{ background: c.color }} />{c.name}</td>
              <td>
                <BudgetInput
                  value={c.budget_cents}
                  onSave={(v) => ctx.run(() => ctx.api.updateCategory(c.id, { name: c.name, color: c.color, budget_cents: v }))}
                />
              </td>
              <td className="actions">
                <button onClick={() => { if (confirm(`Delete "${c.name}"? Its transactions will become uncategorized.`)) ctx.run(() => ctx.api.deleteCategory(c.id)); }}>Delete</button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <form className="form-row add-cat" onSubmit={(e) => { e.preventDefault(); if (name.trim()) ctx.run(() => ctx.api.addCategory({ name, color, budget_cents: null })).then((ok) => ok && setName("")); }}>
        <input type="color" value={color} onChange={(e) => setColor(e.target.value)} aria-label="Color" />
        <input placeholder="New category" value={name} onChange={(e) => setName(e.target.value)} aria-label="New category name" />
        <button className="primary" type="submit">Add category</button>
      </form>
    </section>
    </>
  );
}

function BudgetInput({ value, onSave }: { value: number | null; onSave: (v: number | null) => void }) {
  const initial = value === null ? "" : centsToInput(value);
  const [text, setText] = useState(initial);
  const [bad, setBad] = useState(false);
  function commit() {
    if (text.trim() === "") { setBad(false); if (value !== null) onSave(null); return; }
    const c = parseMoney(text);
    if (c === null) { setBad(true); return; }
    setBad(false);
    if (c !== value) onSave(c);
  }
  return (
    <input
      className={bad ? "bad budget-input" : "budget-input"}
      placeholder="No budget"
      inputMode="decimal"
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      aria-label="Monthly budget"
    />
  );
}
