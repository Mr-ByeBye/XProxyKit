use crate::{
    config::{field, list},
    storage::{home, read, verge},
};
use anyhow::{Context, Result, bail, ensure};
use serde_yaml::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    Verge,
    V2,
    Party,
    Nyan,
    File,
}
use Client::*;
#[derive(Clone, Debug)]
pub struct Profile {
    pub path: PathBuf,
    pub title: String,
    pub current: bool,
    pub readonly: bool,
}
pub const ALL: [Client; 4] = [Verge, V2, Party, Nyan];
impl Client {
    pub fn title(self) -> &'static str {
        match self {
            Verge => "Clash Verge Rev",
            Party => "Clash Party",
            Nyan => "Clash Nyanpasu",
            V2 => "v2rayN",
            File => "独立配置",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Verge => "client-verge",
            Party => "client-party",
            Nyan => "client-nyan",
            V2 => "client-v2",
            File => "file",
        }
    }
    fn pref(self) -> PathBuf {
        home().join(format!("{}.path", self.icon()))
    }
    pub fn remember(self, dir: &Path) -> Result<()> {
        fs::create_dir_all(home())?;
        fs::write(self.pref(), dir.to_string_lossy().as_bytes())?;
        Ok(())
    }
    pub fn known(self) -> Option<PathBuf> {
        let app = PathBuf::from(env::var_os("APPDATA")?);
        let mut roots = Vec::new();
        if let Ok(p) = fs::read_to_string(self.pref()) {
            roots.push(PathBuf::from(p))
        }
        match self {
            Verge => roots.push(verge()),
            V2 => {
                if env::var("V2RAYN_LOCAL_APPLICATION_DATA_V2").as_deref() != Ok("1")
                    && let Ok(exe) = env::current_exe()
                    && let Some(d) = exe.parent()
                {
                    roots.push(d.to_owned())
                }
                if let Some(d) = env::var_os("LOCALAPPDATA") {
                    roots.push(PathBuf::from(d).join("v2rayN"))
                }
            }
            Party => roots.extend([app.join("mihomo-party"), app.join("clash-party")]),
            Nyan => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    if let Ok(out) = std::process::Command::new(
                        PathBuf::from(env::var_os("SystemRoot")?).join("System32/reg.exe"),
                    )
                    .args(["query", r"HKCU\Software\Clash Nyanpasu", "/v", "AppDir"])
                    .creation_flags(0x08000000)
                    .output()
                        && let Some((_, path)) =
                            String::from_utf8_lossy(&out.stdout).split_once("REG_SZ")
                    {
                        let root = PathBuf::from(path.trim());
                        if root.is_absolute() {
                            roots.push(root)
                        }
                    }
                }
                roots.push(app.join("Clash Nyanpasu/config"))
            }
            File => return None,
        }
        roots.into_iter().find(|r| self.root(r).is_some())
    }
    pub fn root(self, path: &Path) -> Option<PathBuf> {
        let d = if path.is_file() { path.parent()? } else { path };
        let (places, index) = match self {
            V2 => (vec!["guiConfigs", ""], "guiNDB.db"),
            Verge => (
                vec![
                    ".config/io.github.clash-verge-rev.clash-verge-rev",
                    ".config",
                    "",
                ],
                "profiles.yaml",
            ),
            Party => (vec!["data", ""], "profile.yaml"),
            Nyan => (
                vec![".config/clash-nyanpasu", "clash-nyanpasu", "config", ""],
                "profiles.yaml",
            ),
            File => return None,
        };
        places
            .into_iter()
            .map(|p| d.join(p))
            .find(|p| p.join(index).is_file())
    }
    pub fn locate(self, path: &Path) -> Result<(PathBuf, bool)> {
        let dir = self
            .root(path)
            .context("未找到客户端数据，请选择便携目录或配置目录")?;
        if self == V2 {
            return Ok((dir.join("guiNDB.db"), true));
        }
        let p = self
            .profiles(&dir)?
            .into_iter()
            .find(|p| p.current)
            .context("找不到当前配置，请选择可用的源文件")?;
        Ok((p.path, p.readonly))
    }
    pub fn profiles(self, dir: &Path) -> Result<Vec<Profile>> {
        ensure!(matches!(self, Verge | Party | Nyan), "请选择 Clash 客户端");
        let party = self == Party;
        let index = dir.join(if party {
            "profile.yaml"
        } else {
            "profiles.yaml"
        });
        let data: Value = serde_yaml::from_str(&read(&index)?)
            .map_err(|_| anyhow::anyhow!("客户端索引格式错误"))?;
        let id = field(&data, "current");
        let mut profiles = vec![];
        for p in list(&data, "items") {
            let uid = field(p, if party { "id" } else { "uid" });
            if uid.is_empty()
                || (!p["config"].is_mapping() && !matches!(field(p, "type"), "local" | "remote"))
            {
                continue;
            }
            if let Ok((path, readonly)) = self.profile_path(dir, p, uid) {
                let title = field(p, "name").trim();
                profiles.push(Profile {
                    title: if title.is_empty() {
                        uid.into()
                    } else {
                        title.into()
                    },
                    path,
                    readonly,
                    current: id == uid,
                });
            }
        }
        profiles.sort_by_key(|p| !p.current);
        ensure!(
            !profiles.is_empty(),
            "没有可用的本地源文件，组合配置请打开具体 YAML"
        );
        Ok(profiles)
    }
    fn profile_path(self, dir: &Path, p: &Value, id: &str) -> Result<(PathBuf, bool)> {
        let party = self == Party;
        let (file, local) = if party {
            (
                format!("{id}.yaml"),
                field(p, "type") == "local"
                    && id != "local"
                    && p["pluginId"].is_null()
                    && p["url"].as_str().is_none_or(str::is_empty),
            )
        } else if p["config"].is_mapping() {
            ensure!(self == Nyan, "这是 Nyanpasu 的配置目录");
            let src = &p["config"]["source"];
            let b = &src["binding"];
            ensure!(
                field(&p["config"], "type") == "file",
                "组合配置没有单一源文件，请打开具体文件"
            );
            if field(src, "type") == "local" {
                (field(b, "file").to_owned(), field(b, "type") == "managed")
            } else {
                (field(src, "file").to_owned(), false)
            }
        } else {
            (field(p, "file").to_owned(), field(p, "type") == "local")
        };
        let f = Path::new(&file);
        ensure!(
            f.file_name() == Some(f.as_os_str())
                && !file.contains(':')
                && matches!(
                    f.extension()
                        .and_then(|x| x.to_str())
                        .map(str::to_ascii_lowercase)
                        .as_deref(),
                    Some("yaml" | "yml")
                ),
            "配置索引的文件路径无效"
        );
        let base = dir.join("profiles");
        let path = base.join(f);
        ensure!(path.is_file(), "索引中的配置文件不存在");
        let safe = local
            && !base.is_symlink()
            && !path.is_symlink()
            && path.canonicalize()?.parent() == Some(base.canonicalize()?.as_path());
        Ok((path, !safe))
    }
}
pub fn infer(root: &Path) -> Client {
    if root.join("profile.yaml").exists() {
        Party
    } else if read(&root.join("profiles.yaml"))
        .ok()
        .and_then(|s| serde_yaml::from_str::<Value>(&s).ok())
        .is_some_and(|d| list(&d, "items").iter().any(|p| p["config"].is_mapping()))
    {
        Nyan
    } else {
        Verge
    }
}
pub fn discover(dir: &Path) -> Result<(PathBuf, bool)> {
    if dir.join("profile.yaml").exists() || dir.join("profiles.yaml").exists() {
        return infer(dir).locate(dir);
    }
    for c in [Party, Nyan, Verge] {
        if c.root(dir).is_some() {
            return c.locate(dir);
        }
    }
    for f in ["config.yaml", "config.yml"] {
        let p = dir.join(f);
        if p.is_file() {
            return Ok((p, false));
        }
    }
    bail!("未找到客户端索引，请直接打开配置文件")
}
pub fn protected(path: &Path) -> bool {
    let Some(dir) = path.parent() else {
        return false;
    };
    let filename = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if matches!(
        filename.as_str(),
        "clash-verge.yaml"
            | "profiles.yaml"
            | "profile.yaml"
            | "override.yaml"
            | "clash-verge-check.yaml"
    ) {
        return true;
    }
    for root in dir.ancestors().take(3) {
        if root.join("profiles.yaml").exists() || root.join("profile.yaml").exists() {
            return !infer(root).profiles(root).is_ok_and(|profiles| {
                let mut found = profiles.iter().filter(|p| p.path == path);
                found.next().is_some_and(|p| !p.readonly) && found.next().is_none()
            });
        }
    }
    false
}

pub fn by_exe(path: &Path) -> Option<Client> {
    match path.file_name()?.to_str()?.to_ascii_lowercase().as_str() {
        "clash-verge.exe" => Some(Verge),
        "v2rayn.exe" => Some(V2),
        "clash party.exe" | "mihomo party.exe" => Some(Party),
        "clash nyanpasu.exe" => Some(Nyan),
        _ => None,
    }
}
pub fn identify(dir: &Path) -> Option<Client> {
    if V2.root(dir).is_some() {
        return Some(V2);
    }
    if Party.root(dir).is_some() {
        return Some(Party);
    }
    if let Some(p) = Nyan.root(dir).or_else(|| Verge.root(dir)) {
        return Some(infer(&p));
    }
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .find_map(|e| by_exe(&e.path()))
}
impl Client {
    pub fn resolve(self, path: &Path) -> Result<PathBuf> {
        let d = if path.is_file() {
            path.parent().context("请选择客户端目录")?
        } else {
            path
        };
        if self.root(d).is_some() {
            return Ok(d.to_owned());
        }
        let installed = fs::read_dir(d)?
            .flatten()
            .any(|e| by_exe(&e.path()) == Some(self));
        ensure!(installed, "没有找到客户端程序或数据文件，请重新选择目录");
        ensure!(
            !d.join("PORTABLE").exists() && !d.join(".config/PORTABLE").exists(),
            "便携版还没有配置，请在客户端中创建后再选择"
        );
        ensure!(
            self != V2 || env::var("V2RAYN_LOCAL_APPLICATION_DATA_V2").as_deref() == Ok("1"),
            "请选择包含 guiConfigs 的 v2rayN 目录"
        );
        let app = PathBuf::from(env::var_os("APPDATA").context("未设置 APPDATA")?);
        let p = match self {
            Verge => verge(),
            Party => app.join("mihomo-party"),
            Nyan => app.join("Clash Nyanpasu/config"),
            V2 => home().with_file_name("v2rayN"),
            File => bail!("请直接选择文件"),
        };
        ensure!(
            self.root(&p).is_some(),
            "默认数据目录没有索引，请直接选择客户端数据目录"
        );
        Ok(p)
    }
}
