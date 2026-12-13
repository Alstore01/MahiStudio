//! Daily totals only, without prompts, response bodies or account secrets.
use super::*;
use rusqlite::OptionalExtension;
#[derive(Clone, Default, Debug)]
pub struct Meter {
    pub provider: String,
    pub model: String,
    pub calls: i64,
    pub answered: i64,
    pub measured: i64,
    pub tokens: i64,
    pub credits: Option<f64>,
}
impl Vault {
    pub fn clock_label(&self) -> Result<String> {
        Ok(self.db.query_row(
            "SELECT strftime('%d/%m/%Y %H:%M','now','localtime')",
            [],
            |row| row.get(0),
        )?)
    }
    pub fn meter(&self, days: u32) -> Result<Vec<Meter>> {
        ensure!(matches!(days, 1 | 7 | 30), "Periode tidak tersedia.");
        let mut stmt = self.db.prepare(
            "SELECT provider,model,sum(calls),sum(answered),sum(measured),sum(tokens),sum(credits)
          FROM chat_meter LEFT JOIN agent_credits USING(day,provider,model) WHERE day BETWEEN date('now','localtime',?1) AND date('now','localtime')
          GROUP BY provider,model ORDER BY sum(calls) DESC,provider,model",
        )?;
        Ok(stmt
            .query_map([format!("-{} days", days - 1)], |r| {
                Ok(Meter {
                    provider: r.get(0)?,
                    model: r.get(1)?,
                    calls: r.get(2)?,
                    answered: r.get(3)?,
                    measured: r.get(4)?,
                    tokens: r.get(5)?,
                    credits: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn check_calls(&self, max: u32, required: usize) -> Result<()> {
        if max == 0 {
            return Ok(());
        }
        let n: i64 = self.db.query_row(
            "SELECT coalesce(sum(calls),0) FROM chat_meter WHERE day=date('now','localtime')",
            [],
            |r| r.get(0),
        )?;
        let available = i64::from(max).saturating_sub(n).max(0);
        ensure!(
            i64::try_from(required)? <= available,
            "Sisa batas harian {available} panggilan. Tim ini memerlukan {required}. Ubah batas di Setelan → Model → Kuota."
        );
        Ok(())
    }
    pub fn begin_call(&self, provider: &str, model: &str, limit: u32) -> Result<i64> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        self.check_calls(limit, 1)?;
        self.check_account(provider, 1)?;
        let id=tx.query_row("INSERT INTO chat_meter(day,provider,model,calls) VALUES(date('now','localtime'),?1,?2,1)
            ON CONFLICT(day,provider,model) DO UPDATE SET calls=calls+1 RETURNING rowid",params![provider,model],|row|row.get(0))?;
        tx.commit()?;
        Ok(id)
    }
    pub fn finish_call(&self, id: i64, tokens: Option<u64>) -> Result<()> {
        self.finish_usage(id, tokens, None)
    }
    pub fn finish_usage(&self, id: i64, tokens: Option<u64>, credit: Option<f64>) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        let valid = tokens
            .and_then(|t| i64::try_from(t).ok())
            .filter(|t| *t <= i64::from(u32::MAX));
        let n=tx.execute("UPDATE chat_meter SET answered=answered+1,measured=measured+?2,tokens=tokens+?3 WHERE rowid=?1 AND answered<calls",params![id,valid.is_some(),valid.unwrap_or_default()])?;
        ensure!(n == 1, "Catatan panggilan tidak tersedia.");
        if let Some(value) = credit.filter(|n| n.is_finite() && (0.0..=1e12).contains(n)) {
            tx.execute("INSERT INTO agent_credits(day,provider,model,credits) SELECT day,provider,model,?2 FROM chat_meter WHERE rowid=?1
            ON CONFLICT(day,provider,model) DO UPDATE SET credits=agent_credits.credits+excluded.credits",params![id,value])?;
        }
        tx.commit()?;
        Ok(())
    }
}
#[test]
fn totals_are_scoped_and_missing_tokens_are_not_counted() -> Result<()> {
    let d = tempfile::tempdir()?;
    let v = Vault::open_with_key(&d.path().join("db"), &[2; 32])?;
    let id = v.begin_call("A", "model", 3)?;
    v.finish_call(id, Some(432))?;
    let id = v.begin_call("A", "model", 3)?;
    v.finish_call(id, None)?;
    v.begin_call("B", "model", 3)?;
    assert!(v.begin_call("B", "model", 3).is_err());
    let m = v.meter(1)?;
    assert_eq!(
        (m[0].calls, m[0].answered, m[0].measured, m[0].tokens),
        (2, 2, 1, 432)
    );
    assert_eq!(m[1].answered, 0);
    v.db.execute(
        "UPDATE chat_meter SET day=date('now','localtime','-7 days')",
        [],
    )?;
    v.check_calls(3, 3)?;
    assert!(v.meter(7)?.is_empty());
    assert_eq!(v.meter(30)?.len(), 2);
    assert!(v.meter(2).is_err());
    Ok(())
}
#[test]
fn parallel_reviewers_cannot_overrun_local_daily_budget() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("db");
    let v = Vault::open_with_key(&path, &[5; 32])?;
    let mut jobs = vec![];
    for i in 0..5 {
        let peer = Vault::open_with_key(&path, &[5; 32])?;
        jobs.push(std::thread::spawn(move || {
            peer.begin_call("team", &i.to_string(), 2).is_ok()
        }));
    }
    assert_eq!(
        jobs.into_iter()
            .map(|j| j.join().unwrap())
            .filter(|b| *b)
            .count(),
        2
    );
    assert_eq!(v.meter(1)?.len(), 2);
    Ok(())
}
impl Vault {
    pub fn agent_session(&self, chat: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT session FROM chat_agent WHERE task=?1",
                [chat],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn bind_agent_session(&self, chat: &str, id: &str) -> Result<()> {
        ensure!(
            chat.starts_with("@chat-") && !id.is_empty() && id.len() <= 256,
            "Sesi tidak valid."
        );
        let n=self.db.execute("INSERT INTO chat_agent(task,session) VALUES(?1,?2) ON CONFLICT(task) DO UPDATE SET session=excluded.session WHERE session=excluded.session",params![chat,id])?;
        ensure!(n == 1, "Sesi chat sudah berubah.");
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct QuotaState {
    pub now: i64,
    pub midnight: i64,
    pub caps: std::collections::BTreeMap<String, u32>,
    pub rates: Vec<RateWindow>,
    pub today: Vec<Meter>,
}
#[derive(Clone, Debug)]
pub struct RateWindow {
    pub provider: String,
    pub unit: String,
    pub remaining: i64,
    pub total: i64,
    pub updated: i64,
    pub reset: Option<i64>,
}
impl Vault {
    pub fn set_account_cap(&self, key: &str, cap: u32) -> Result<()> {
        ensure!(!key.is_empty() && key.len() <= 512, "Akun tidak valid.");
        if cap == 0 {
            self.db
                .execute("DELETE FROM account_caps WHERE provider=?1", [key])?;
        } else {
            self.db.execute("INSERT INTO account_caps(provider,cap) VALUES(?1,?2) ON CONFLICT(provider) DO UPDATE SET cap=excluded.cap",params![key,cap])?;
        }
        Ok(())
    }
    pub fn check_account(&self, key: &str, required: usize) -> Result<()> {
        let left:Option<i64>=self.db.query_row("SELECT cap - (SELECT coalesce(sum(calls),0) FROM chat_meter WHERE provider=?1 AND day=date('now','localtime')) FROM account_caps WHERE provider=?1",[key],|r|r.get(0)).optional()?;
        if let Some(left) = left {
            ensure!(
                left >= i64::try_from(required)?,
                "Batas lokal {key} tersisa {} panggilan hari ini. Periksa Kuota & pemakaian.",
                left.max(0)
            );
        }
        Ok(())
    }
    pub fn observe_rate(
        &self,
        provider: &str,
        unit: &str,
        remaining: i64,
        total: i64,
        reset_in: Option<u32>,
    ) -> Result<()> {
        ensure!(
            matches!(unit, "token" | "permintaan")
                && total > 0
                && remaining >= 0
                && remaining <= total,
            "Batas tidak valid"
        );
        self.db.execute("INSERT INTO account_rates(provider,unit,remaining,total,updated,reset)
        VALUES(?1,?2,?3,?4,unixepoch(),unixepoch()+?5)
        ON CONFLICT(provider,unit) DO UPDATE SET remaining=excluded.remaining,total=excluded.total,updated=excluded.updated,reset=excluded.reset",
        params![provider,unit,remaining,total,reset_in])?;
        Ok(())
    }
    pub fn quota_state(&self) -> Result<QuotaState> {
        let (now, midnight) = self.db.query_row(
            "SELECT unixepoch(),unixepoch('now','localtime','start of day','+1 day','utc')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let caps = self
            .db
            .prepare("SELECT provider,cap FROM account_caps")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let rates=self.db.prepare("SELECT provider,unit,remaining,total,updated,reset FROM account_rates WHERE updated>=unixepoch()-86400 OR reset>=unixepoch()")?.query_map([],|r|Ok(RateWindow{provider:r.get(0)?,unit:r.get(1)?,remaining:r.get(2)?,total:r.get(3)?,updated:r.get(4)?,reset:r.get(5)?}))?.collect::<rusqlite::Result<_>>()?;
        Ok(QuotaState {
            now,
            midnight,
            caps,
            rates,
            today: self.meter(1)?,
        })
    }
}

#[test]
fn account_limits_are_independent_and_survive_reopen() -> Result<()> {
    let d = tempfile::tempdir()?;
    let file = d.path().join("db");
    let v = Vault::open_with_key(&file, &[12; 32])?;
    v.set_account_cap("A", 1)?;
    assert!(v.check_account("A", 2).is_err());
    v.begin_call("A", "one", 0)?;
    assert!(v.begin_call("A", "two", 0).is_err());
    v.begin_call("B", "two", 0)?;
    v.observe_rate("A", "token", 500, 1000, Some(120))?;
    drop(v);
    let v = Vault::open_with_key(&file, &[12; 32])?;
    let q = v.quota_state()?;
    assert!(q.midnight > q.now && q.midnight <= q.now + 90000);
    assert_eq!(q.rates[0].reset, Some(q.rates[0].updated + 120));
    assert_eq!(q.caps["A"], 1);
    assert_eq!(q.today.len(), 2);
    v.set_account_cap("A", 0)?;
    v.begin_call("A", "two", 0)?;
    Ok(())
}

#[test]
fn only_measured_credits_are_aggregated() -> Result<()> {
    let d = tempfile::tempdir()?;
    let v = Vault::open_with_key(&d.path().join("db"), &[1; 32])?;
    for amount in [Some(0.25), Some(0.125), None] {
        let id = v.begin_call("CodeBuddy", "demo", 0)?;
        v.finish_usage(id, None, amount)?;
    }
    v.begin_call("other", "other", 0)?;
    let rows = v.meter(7)?;
    assert_eq!(rows[0].credits, Some(0.375));
    assert_eq!(rows[1].credits, None);
    Ok(())
}
