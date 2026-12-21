use serde_json::{json, Value};
use std::{
    env,
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

extern "C" {
    fn read_profiles(data: *mut u16, capacity: u32) -> i32;
    fn write_profiles(data: *const u16, length: u32) -> i32;
    fn desktop_path(data: *mut u16, capacity: u32) -> i32;
    fn desktop_pids(pids: *mut u32, capacity: u32) -> u32;
    fn focus_desktop(pid: u32) -> i32;
    fn process_start(pid: u32) -> u64;
    fn open_url(url: *const u16) -> i32;
}

pub type Result<T> = std::result::Result<T, &'static str>;

pub fn github() -> Result<()> {
    open("https://github.com/linksyne/auufc#privacy")
}

pub fn browse(url: &str) -> Result<()> {
    if !["https://auth.openai.com/", "https://chatgpt.com/"]
        .iter()
        .any(|s| url.starts_with(s))
        || url.chars().any(char::is_control)
    {
        return Err("Codex вернул неизвестный адрес входа");
    }
    open(url)
}

fn open(url: &str) -> Result<()> {
    let s: Vec<u16> = url.encode_utf16().chain([0]).collect();
    if unsafe { open_url(s.as_ptr()) } == 0 {
        return Err("Не удалось открыть браузер");
    }
    Ok(())
}

pub fn desktop() -> Option<PathBuf> {
    let mut buf = [0u16; 4096];
    if unsafe { desktop_path(buf.as_mut_ptr(), 4096) } == 0 {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|c| *c == 0)?],
    )))
}

fn launcher() -> Result<PathBuf> {
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let folder = PathBuf::from(local).join("Microsoft/WindowsApps/OpenAI.Codex_2p2nqsd0c76g0");
        for alias in ["chatgpt-desktop.exe", "codex-desktop.exe"] {
            let path = folder.join(alias);
            if path.try_exists().unwrap_or(false) {
                return Ok(path);
            }
        }
    }
    desktop().ok_or("Сначала откройте приложение Codex")
}

pub fn windows() -> Vec<u32> {
    let mut ids = vec![0u32; 128];
    let n = unsafe { desktop_pids(ids.as_mut_ptr(), 128) };
    ids.truncate(n as usize);
    ids
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub id: String,
    pub label: String,
}

impl Profile {
    pub fn primary() -> Self {
        Self {
            id: "default".into(),
            label: "Основной".into(),
        }
    }
    pub fn is_primary(&self) -> bool {
        self.id == "default"
    }
    pub fn root(&self) -> Result<PathBuf> {
        let dir = env::var_os("LOCALAPPDATA").ok_or("Нет каталога LocalAppData")?;
        Ok(PathBuf::from(dir)
            .join("AUUFC")
            .join("profiles")
            .join(&self.id))
    }
    pub fn setup(&self, cmd: &mut Command) -> Result<()> {
        if !self.is_primary() {
            let root = self.root()?;
            let home = root.join("codex");
            fs::create_dir_all(&home).map_err(|_| "Не удалось создать каталог профиля")?;
            cmd.env("CODEX_HOME", &home)
                .env("CODEX_ELECTRON_USER_DATA_PATH", root.join("desktop"))
                .env_remove("OPENAI_API_KEY")
                .env_remove("CODEX_API_KEY")
                .env_remove("CODEX_ACCESS_TOKEN");
        }
        Ok(())
    }
    pub fn new(name: &str) -> Result<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "Проверьте часы Windows")?;
        let p = Self {
            id: format!("{:032x}", now.as_nanos()),
            label: name.trim().into(),
        };
        let root = p.root()?;
        if root.exists() {
            return Err("Не удалось создать новый профиль");
        }
        Ok(p)
    }
    fn saved_pid(&self) -> Option<u32> {
        if self.is_primary() {
            return None;
        }
        let data = fs::read_to_string(self.root().ok()?.join("desktop.pid")).ok()?;
        let (pid, stamp) = data.split_once(' ')?;
        let pid = pid.parse().ok()?;
        let stamp: u64 = stamp.parse().ok()?;
        (stamp != 0 && unsafe { process_start(pid) } == stamp).then_some(pid)
    }
    pub fn activate(&self, profiles: &[Profile]) -> Result<&'static str> {
        let pids = windows();
        let pid = if self.is_primary() {
            pids.into_iter()
                .find(|pid| !profiles.iter().any(|p| p.saved_pid() == Some(*pid)))
        } else {
            self.saved_pid()
        };
        if let Some(pid) = pid {
            match unsafe { focus_desktop(pid) } {
                1 => return Ok("Окно Codex открыто"),
                2 => return Ok("Выберите мигающее окно на панели задач"),
                _ => {}
            }
        }
        let path = launcher()?;
        let mut cmd = Command::new(&path);
        self.setup(&mut cmd)?;
        if !self.is_primary() {
            let root = self.root()?;
            let mut arg = OsString::from("--user-data-dir=");
            arg.push(root.join("desktop"));
            cmd.arg(arg).current_dir(&root);
        }
        let child = cmd
            .spawn()
            .map_err(|_| "Windows не удалось запустить Codex")?;
        if !self.is_primary() {
            let pid = child.id();
            let stamp = unsafe { process_start(pid) };
            fs::write(self.root()?.join("desktop.pid"), format!("{pid} {stamp}"))
                .map_err(|_| "Не удалось запомнить окно")?;
        }
        Ok("Запускаем окно Codex")
    }
}

pub fn valid_label(name: &str) -> bool {
    let name = name.trim();
    (1..=24).contains(&name.chars().count()) && !name.chars().any(char::is_control)
}

fn decode(raw: &str) -> Result<Vec<Profile>> {
    let invalid = "Не удалось прочитать список профилей";
    let items: Vec<Value> = serde_json::from_str(raw).map_err(|_| invalid)?;
    let mut result = vec![];
    for item in items {
        let id = item["id"].as_str().ok_or(invalid)?;
        let label = item["label"].as_str().ok_or(invalid)?;
        let custom = id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        if !valid_label(label)
            || (if result.is_empty() {
                id != "default"
            } else {
                !custom
            })
            || result.iter().any(|p: &Profile| p.id == id)
        {
            return Err(invalid);
        }
        result.push(Profile {
            id: id.into(),
            label: label.into(),
        });
    }
    if result.is_empty() {
        return Err(invalid);
    }
    Ok(result)
}

pub fn load() -> Result<Vec<Profile>> {
    let mut buf = vec![0u16; 32768];
    match unsafe { read_profiles(buf.as_mut_ptr(), buf.len() as u32) } {
        0 => Ok(vec![Profile::primary()]),
        1 => decode(&String::from_utf16_lossy(
            &buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())],
        )),
        _ => Err("Не удалось открыть реестр Windows"),
    }
}

pub fn save(profiles: &[Profile]) -> Result<()> {
    let list: Vec<_> = profiles
        .iter()
        .map(|p| json!({"id":p.id,"label":p.label}))
        .collect();
    let buf: Vec<u16> = Value::Array(list)
        .to_string()
        .encode_utf16()
        .chain([0])
        .collect();
    if buf.len() > 32768 || unsafe { write_profiles(buf.as_ptr(), buf.len() as u32) } == 0 {
        return Err("Не удалось сохранить список в реестре");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows() {
        let raw = r#"[{"id":"default","label":"Основной"},{"id":"00000000000000000000000000000001","label":"Рабочий"}]"#;
        assert_eq!(decode(raw).unwrap().len(), 2);
        assert!(decode(&raw.replace("00000000000000000000000000000001", "../other")).is_err());
        assert!(decode("[]").is_err());
    }
    #[test]
    fn labels() {
        assert!(valid_label("Мой аккаунт"));
        assert!(!valid_label("  "));
        assert!(!valid_label("a\nb"));
    }
    #[test]
    fn reject_other_origins() {
        assert!(browse("https://auth.openai.com.evil.example/").is_err());
        assert!(browse("file:///bad").is_err());
    }
}
