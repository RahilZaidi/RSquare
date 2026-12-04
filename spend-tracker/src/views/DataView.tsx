import { useEffect, useState } from "react";
import type { Ctx } from "../App";
import { isDesktop } from "../api";
import type { StorageInfo } from "../types";
import { todayISO } from "../money";

export function DataView({ ctx, setError }: { ctx: Ctx; setError: (e: string | null) => void }) {
  const [info, setInfo] = useState<StorageInfo | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [negExpense, setNegExpense] = useState(true);

  useEffect(() => { ctx.api.storageInfo().then(setInfo).catch((e) => setError(String(e))); }, [ctx.api, setError]);

  async function guard(f: () => Promise<string | null>) {
    try { setError(null); setMsg(null); const m = await f(); if (m) setMsg(m); await ctx.reload(); }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  }

  const dialog = () => import("@tauri-apps/plugin-dialog");

  return (
    <>
      <section className="card">
        <h3>Where your data lives</h3>
        {info && (
          <dl className="info">
            <dt>Database file</dt><dd><code>{info.db_path}</code></dd>
            <dt>Automatic backups</dt><dd><code>{info.backups_dir}</code> <small>(one per day, last 14 kept)</small></dd>
            <dt>Size</dt><dd>{(info.size_bytes / 1024).toFixed(1)} KB</dd>
          </dl>
        )}
        <p className="hint">Everything is stored in one SQLite file on this Mac. Nothing is uploaded anywhere. You can open the file with any SQLite tool.</p>
        {!isDesktop && <p className="form-error">Browser demo: file features are disabled. Run the desktop app to use them.</p>}
      </section>

      <section className="card">
        <h3>Backup &amp; location</h3>
        <div className="btn-row">
          <button disabled={!isDesktop} onClick={() => guard(async () => {
            const p = await (await dialog()).save({ defaultPath: `spending-backup-${todayISO()}.db`, filters: [{ name: "SQLite database", extensions: ["db"] }] });
            if (!p) return null;
            await ctx.api.backupTo(p);
            return `Backup saved to ${p}`;
          })}>Back up now…</button>
          <button disabled={!isDesktop} onClick={() => guard(async () => {
            const p = await (await dialog()).save({ defaultPath: "spending.db", filters: [{ name: "SQLite database", extensions: ["db"] }] });
            if (!p) return null;
            const next = await ctx.api.moveDatabase(p);
            setInfo(next);
            return `Now using ${next.db_path}. The old file was left where it was.`;
          })}>Move database…</button>
        </div>
        <p className="hint">“Move database” copies your data to a new place (an iCloud Drive folder, an external drive) and switches to it. Avoid running the app on two Macs against the same synced file at once.</p>
      </section>

      <section className="card">
        <h3>CSV import &amp; export</h3>
        <label className="check">
          <input type="checkbox" checked={negExpense} onChange={(e) => setNegExpense(e.target.checked)} />
          In my bank’s file, spending is shown as negative amounts
        </label>
        <div className="btn-row">
          <button disabled={!isDesktop} onClick={() => guard(async () => {
            const p = await (await dialog()).open({ multiple: false, filters: [{ name: "CSV", extensions: ["csv"] }] });
            if (!p || Array.isArray(p)) return null;
            const r = await ctx.api.importCsv(p, negExpense);
            return `Imported ${r.imported}, skipped ${r.skipped_duplicates} duplicates and ${r.skipped_invalid} unreadable rows.`;
          })}>Import CSV…</button>
          <button disabled={!isDesktop} onClick={() => guard(async () => {
            const p = await (await dialog()).save({ defaultPath: `transactions-${todayISO()}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
            if (!p) return null;
            await ctx.api.exportCsv(p);
            return `Exported to ${p}`;
          })}>Export CSV…</button>
        </div>
        <p className="hint">Import needs a date column, a description/merchant column, and an amount (or debit/credit) column. Re-importing the same statement won’t create duplicates.</p>
        {msg && <p className="ok">{msg}</p>}
      </section>
    </>
  );
}
