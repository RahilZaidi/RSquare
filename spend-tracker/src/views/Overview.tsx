import { useState } from "react";
import { Bar, BarChart, CartesianGrid, Cell, Pie, PieChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import type { Ctx } from "../App";
import { formatMoney, periodLabel, monthlyTrend, shiftMonth, summarize, todayISO, periodKey } from "../money";

export function Overview({ ctx }: { ctx: Ctx }) {
  const [month, setMonth] = useState(periodKey(todayISO(), ctx.startDay));
  const s = summarize(ctx.txs, ctx.cats, month, ctx.startDay);
  const trend = monthlyTrend(ctx.txs, month, ctx.startDay);
  const pie = s.byCategory.filter((r) => r.spent > 0).map((r) => ({ name: r.name, value: r.spent / 100, color: r.color }));
  const budgeted = s.byCategory.filter((r) => r.budget !== null);

  return (
    <>
      <div className="month-nav">
        <button onClick={() => setMonth(shiftMonth(month, -1))} aria-label="Previous month">‹</button>
        <h2>{periodLabel(month, ctx.startDay)}</h2>
        <button onClick={() => setMonth(shiftMonth(month, 1))} aria-label="Next month">›</button>
      </div>

      <div className="kpis">
        <div className="kpi"><span>Spent</span><strong>{formatMoney(s.spent)}</strong></div>
        <div className="kpi"><span>Income</span><strong>{formatMoney(s.income)}</strong></div>
        <div className={"kpi " + (s.income - s.spent < 0 ? "neg" : "pos")}>
          <span>Net</span><strong>{formatMoney(s.income - s.spent)}</strong>
        </div>
      </div>

      <div className="grid2">
        <section className="card">
          <h3>By category</h3>
          {pie.length === 0 ? <p className="empty">No spending this month.</p> : (
            <div className="pie-wrap">
              <ResponsiveContainer width="50%" height={200}>
                <PieChart>
                  <Pie data={pie} dataKey="value" nameKey="name" innerRadius={50} outerRadius={85} paddingAngle={2}>
                    {pie.map((p) => <Cell key={p.name} fill={p.color} />)}
                  </Pie>
                  <Tooltip formatter={(v: number) => formatMoney(Math.round(v * 100))} />
                </PieChart>
              </ResponsiveContainer>
              <ul className="legend">
                {s.byCategory.filter((r) => r.spent > 0).map((r) => (
                  <li key={r.name}><i style={{ background: r.color }} />{r.name}<b>{formatMoney(r.spent)}</b></li>
                ))}
              </ul>
            </div>
          )}
        </section>

        <section className="card">
          <h3>Last 6 months</h3>
          <ResponsiveContainer width="100%" height={200}>
            <BarChart data={trend}>
              <CartesianGrid strokeDasharray="3 3" vertical={false} />
              <XAxis dataKey="month" tickLine={false} />
              <YAxis tickFormatter={(v) => `$${v}`} width={55} tickLine={false} axisLine={false} />
              <Tooltip formatter={(v: number) => formatMoney(Math.round(v * 100))} />
              <Bar dataKey="spent" fill="#2e7d5a" radius={[4, 4, 0, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </section>
      </div>

      <section className="card">
        <h3>Budgets</h3>
        {budgeted.length === 0 ? <p className="empty">Set monthly budgets on the Budgets tab to track them here.</p> : (
          <div className="budgets">
            {budgeted.map((r) => {
              const pct = r.budget! > 0 ? (r.spent / r.budget!) * 100 : 0;
              return (
                <div key={r.name} className="budget-row">
                  <div className="budget-head">
                    <span><i className="dot" style={{ background: r.color }} />{r.name}</span>
                    <span className={pct > 100 ? "over" : ""}>
                      {formatMoney(r.spent)} / {formatMoney(r.budget!)}
                      {pct > 100 && ` (${formatMoney(r.spent - r.budget!)} over)`}
                    </span>
                  </div>
                  <div className="bar"><div className={pct > 100 ? "fill over" : pct > 85 ? "fill warn" : "fill"} style={{ width: `${Math.min(pct, 100)}%` }} /></div>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </>
  );
}
