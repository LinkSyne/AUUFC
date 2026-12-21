use crate::accounts::{self, Profile, Result};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const MISSING: &str = "Откройте Codex или установите Codex CLI";
const DISCONNECTED: &str = "Нет связи с Codex";
const CANCELLED: &str = "Вход отменён";

#[derive(Default, Debug)]
pub struct Limit {
    pub left: f64,
    pub reset: Option<i64>,
}

#[derive(Default)]
pub struct Stats {
    pub plan: String,
    pub email: String,
    pub short: Option<Limit>,
    pub week: Option<Limit>,
    pub credits: Option<String>,
    pub total: Option<u64>,
    pub peak: Option<u64>,
    pub signed_in: bool,
    pub note: &'static str,
}

pub fn executable() -> Result<PathBuf> {
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let path = PathBuf::from(local).join("OpenAI/Codex/bin");
        if let Ok(entries) = fs::read_dir(path) {
            let latest = entries
                .flatten()
                .map(|e| e.path().join("codex.exe"))
                .filter(|p| p.is_file())
                .max_by_key(|p| p.metadata().ok().and_then(|m| m.modified().ok()));
            if let Some(p) = latest {
                return Ok(p);
            }
        }
    }
    if let Some(app) = accounts::desktop() {
        if let Some(dir) = app.parent() {
            let path = dir.join("resources/codex.exe");
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    let paths = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&paths)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("codex.exe"))
        .find(|p| p.is_file())
        .ok_or(MISSING)
}

struct Server {
    child: Child,
    messages: Receiver<Value>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..10 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn connect(profile: &Profile, cancel: Arc<AtomicBool>) -> Result<Self> {
        let mut cmd = Command::new(executable()?);
        profile.setup(&mut cmd)?;
        if let Some(dir) = env::var_os("LOCALAPPDATA") {
            cmd.current_dir(dir);
        }
        let mut child = cmd
            .arg("app-server")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| MISSING)?;
        let out = child.stdout.take().ok_or(DISCONNECTED)?;
        let (send, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(out)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                    if send.send(msg).is_err() {
                        break;
                    }
                }
            }
        });
        let mut s = Self {
            child,
            messages,
            cancel,
        };
        s.send(json!({"method":"initialize","id":0,"params":{"clientInfo":{"name":"auufc","version":env!("CARGO_PKG_VERSION"),"title":"AUUFC"},"capabilities":{"experimentalApi":true,"requestAttestation":false}}}))?;
        let init = s.response(0, 30)?;
        if !profile.is_primary() {
            let home = init["codexHome"]
                .as_str()
                .ok_or("Codex не подтвердил путь профиля")?;
            let target = profile.root()?.join("codex");
            if fs::canonicalize(home).ok()
                != Some(fs::canonicalize(&target).map_err(|_| "Профиль недоступен")?)
            {
                return Err("Codex не поддерживает отдельный профиль");
            }
        }
        s.send(json!({"method":"initialized","params":{}}))?;
        Ok(s)
    }
    fn send(&mut self, v: Value) -> Result<()> {
        let input = self.child.stdin.as_mut().ok_or(DISCONNECTED)?;
        writeln!(input, "{v}")
            .and_then(|_| input.flush())
            .map_err(|_| DISCONNECTED)
    }
    fn next(&self, until: Instant) -> Result<Value> {
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED);
            }
            if Instant::now() >= until {
                return Err("Codex не ответил вовремя");
            }
            match self.messages.recv_timeout(Duration::from_millis(150)) {
                Ok(msg) => return Ok(msg),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err(DISCONNECTED),
            }
        }
    }
    fn response(&self, id: i32, seconds: u64) -> Result<Value> {
        let until = Instant::now() + Duration::from_secs(seconds);
        loop {
            let m = self.next(until)?;
            if m["id"] == id && m.get("method").is_none() {
                return m.get("result").cloned().ok_or("Codex отклонил запрос");
            }
        }
    }
    fn login(&mut self) -> Result<()> {
        self.send(json!({"id":10,"method":"account/login/start","params":{"type":"chatgpt"}}))?;
        let r = self.response(10, 25)?;
        let id = r["loginId"].as_str().ok_or("Codex не запустил вход")?;
        let result = (|| {
            accounts::browse(r["authUrl"].as_str().ok_or("Нет адреса входа")?)?;
            let until = Instant::now() + Duration::from_secs(300);
            loop {
                let msg = self.next(until)?;
                if msg["method"] == "account/login/completed" && msg["params"]["loginId"] == id {
                    if msg["params"]["success"] == true {
                        return Ok(());
                    }
                    return Err("Повторите вход в браузере");
                }
            }
        })();
        if result.is_err() {
            let _ =
                self.send(json!({"id":11,"method":"account/login/cancel","params":{"loginId":id}}));
        }
        result
    }
}

pub fn monitor(
    profile: &Profile,
    cancel: Arc<AtomicBool>,
    mut publish: impl FnMut(Result<Stats>) -> bool,
) {
    let mut connection = None;
    let mut delay = 1;
    while !cancel.load(Ordering::Relaxed) {
        let started = Instant::now();
        let batch = (|| {
            if connection.is_none() {
                connection = Some(Server::connect(profile, cancel.clone())?)
            }
            read_stats(connection.as_mut().ok_or(DISCONNECTED)?, false)
        })();
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if batch.is_err() {
            connection = None;
            delay = (delay * 2).min(30);
        } else {
            delay = 1
        }
        if !publish(batch) {
            break;
        }
        let next = started + Duration::from_secs(delay);
        while Instant::now() < next && !cancel.load(Ordering::Relaxed) {
            thread::sleep(
                next.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(100)),
            );
        }
    }
}

pub fn fetch(profile: &Profile, login: bool, cancel: Arc<AtomicBool>) -> Result<Stats> {
    let mut s = Server::connect(profile, cancel)?;
    if login {
        s.login()?
    }
    read_stats(&mut s, login)
}

fn read_stats(s: &mut Server, login: bool) -> Result<Stats> {
    s.send(json!({"id":1,"method":"account/read","params":{"refreshToken":false}}))?;
    let account = s.response(1, 20)?;
    let acc = &account["account"];
    if acc.is_null() {
        if login {
            return Err("Codex не подтвердил вход");
        }
        return Ok(Stats {
            plan: "Нет входа".into(),
            note: "Войдите через раздел аккаунтов",
            ..Default::default()
        });
    }
    if acc["type"] != "chatgpt" {
        return Ok(Stats {
            signed_in: true,
            plan: if acc["type"] == "apiKey" {
                "API"
            } else {
                "Другой провайдер"
            }
            .into(),
            note: "Лимиты плана доступны при входе через ChatGPT",
            ..Default::default()
        });
    }
    s.send(json!({"id":2,"method":"account/rateLimits/read","params":{"excludeResetCreditDetails":true}}))?;
    s.send(json!({"id":3,"method":"account/usage/read","params":{}}))?;
    let until = Instant::now() + Duration::from_secs(23);
    let (mut limits, mut usage) = (None, None);
    while limits.is_none() || usage.is_none() {
        let m = s.next(until)?;
        if m.get("method").is_some() {
            continue;
        }
        if m["id"] == 2 && m.get("error").is_some() {
            return Err("Не удалось обновить лимиты");
        }
        match m["id"].as_i64() {
            Some(2) => limits = Some(m["result"].clone()),
            Some(3) => usage = Some(m["result"].clone()),
            _ => {}
        }
    }
    Ok(parse(
        acc,
        &limits.unwrap_or_default(),
        &usage.unwrap_or_default(),
    ))
}

fn parse(account: &Value, limits: &Value, usage: &Value) -> Stats {
    let bucket = limits
        .pointer("/rateLimitsByLimitId/codex")
        .filter(|v| v.is_object())
        .unwrap_or(&limits["rateLimits"]);
    let raw = bucket["planType"]
        .as_str()
        .or(account["planType"].as_str())
        .unwrap_or("ChatGPT");
    let mut plan = raw.replace('_', " ");
    if let Some(first) = plan.get_mut(0..1) {
        first.make_ascii_uppercase()
    }
    let mut stats = Stats {
        plan,
        signed_in: true,
        email: account["email"].as_str().unwrap_or_default().into(),
        total: usage["summary"]["lifetimeTokens"].as_u64(),
        peak: usage["summary"]["peakDailyTokens"].as_u64(),
        ..Default::default()
    };
    let credits = &bucket["credits"];
    stats.credits = if credits["unlimited"] == true {
        Some("Без лимита".into())
    } else {
        credits["balance"]
            .as_str()
            .map(str::to_string)
            .or_else(|| (credits["hasCredits"] == false).then(|| "0".into()))
    };
    for key in ["primary", "secondary"] {
        let w = &bucket[key];
        let Some(used) = w["usedPercent"].as_f64() else {
            continue;
        };
        let val = Some(Limit {
            left: (100. - used).clamp(0., 100.),
            reset: w["resetsAt"].as_i64(),
        });
        match w["windowDurationMins"].as_i64() {
            Some(300) => stats.short = val,
            Some(10080) => stats.week = val,
            _ => {}
        }
    }
    stats.note = if limits["ordinaryUsageAllowed"] == false {
        "Включённый лимит сейчас недоступен"
    } else if stats.short.is_none() && stats.week.is_none() {
        "Codex не передал данные о лимитах"
    } else if stats.total.is_none() {
        "Статистика токенов недоступна"
    } else {
        ""
    };
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversed_windows() {
        let data = json!({"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":35,"windowDurationMins":10080,"resetsAt":1234},"secondary":{"usedPercent":91,"windowDurationMins":300},"credits":{"balance":"0"}}}});
        let s = parse(
            &json!({"planType":"plus"}),
            &data,
            &json!({"summary":{"lifetimeTokens":12345678901u64}}),
        );
        assert_eq!(s.plan, "Plus");
        assert_eq!(s.short.unwrap().left, 9.);
        let w = s.week.unwrap();
        assert_eq!((w.left, w.reset), (65., Some(1234)));
        assert_eq!(s.credits.as_deref(), Some("0"));
        assert_eq!(s.total, Some(12345678901));
    }
    #[test]
    fn unknown_is_not_zero() {
        let d = json!({"rateLimits":{"primary":{"usedPercent":80,"windowDurationMins":15}}});
        let s = parse(&Value::Null, &d, &Value::Null);
        assert!(s.short.is_none() && s.week.is_none() && s.credits.is_none() && s.total.is_none());
    }
    #[test]
    #[ignore]
    fn live_account() {
        let s = fetch(&Profile::primary(), false, Arc::default()).unwrap();
        assert!(s.signed_in && s.short.is_some() && s.week.is_some());
        assert!(s.short.unwrap().reset.is_some() && s.week.unwrap().reset.is_some());
        assert!(s.total.is_some());
    }
    #[test]
    #[ignore]
    fn live_monitor() {
        let cancel = Arc::<AtomicBool>::default();
        let mut times = Vec::new();
        monitor(&Profile::primary(), cancel, |result| {
            let stats = result.unwrap();
            assert!(stats.week.is_some() && stats.short.is_some() && stats.total.is_some());
            times.push(Instant::now());
            times.len() < 3
        });
        assert_eq!(times.len(), 3);
        assert!(times[2].duration_since(times[0]) >= Duration::from_secs(1));
    }
    #[test]
    #[ignore]
    fn desktop_visible() {
        assert!(!accounts::windows().is_empty());
        assert!(accounts::desktop().unwrap().is_file());
    }
}
