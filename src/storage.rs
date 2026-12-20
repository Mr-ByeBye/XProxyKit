pub use crate::clients::{discover, protected};
use crate::config;
use anyhow::{Context, Result, bail, ensure};

use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub fn home() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("XProxyKit")
}
pub fn verge() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("io.github.clash-verge-rev.clash-verge-rev")
}
pub fn read(path: &Path) -> Result<String> {
    ensure!(
        path.metadata()?.len() <= 16 * 1024 * 1024,
        "文件超过 16 MiB，请拆分后再打开"
    );
    fs::read_to_string(path).context("请检查文件权限及 UTF-8 编码")
}
fn history(p: &Path) -> PathBuf {
    p.parent()
        .unwrap_or(Path::new("."))
        .join(".xproxykit-backups")
        .join(p.file_name().unwrap_or_default())
}
pub fn latest(p: &Path) -> Option<PathBuf> {
    fs::read_dir(history(p))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bak") && p.is_file())
        .max()
}
pub fn save(path: &Path, content: &str, baseline: Option<&str>) -> Result<()> {
    ensure!(
        path.extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| matches!(e.to_lowercase().as_str(), "yaml" | "yml")),
        "请保存为 .yaml 或 .yml 文件"
    );
    ensure!(!protected(path), "客户端管理的文件受保护，请另存到其他目录");
    ensure!(!path.is_symlink(), "请直接选择目标文件，避免替换符号链接");
    let parsed = config::parse(content)?;
    config::validate(&parsed)?;
    let parent = path.parent().context("找不到保存目录")?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(content.as_bytes())?;
    tmp.as_file().sync_all()?;
    if path.try_exists()? {
        let before = read(path)?;
        if let Some(base) = baseline {
            ensure!(
                base == before,
                "文件已被其他程序修改，请另存为新文件或重新打开"
            )
        }
        if before == content {
            return Ok(());
        }
        let dir = history(path);
        fs::create_dir_all(&dir)?;
        let mut backup = fs::File::create_new(dir.join(format!(
            "{}.bak",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        )))?;
        backup.write_all(before.as_bytes())?;
        backup.sync_all()?;
        ensure!(read(path)? == before, "保存期间原文件发生变化，请另存");
        tmp.persist(path)?;
    } else {
        ensure!(baseline.is_none(), "原文件已被移走，请另存");
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}
pub fn geo_status(dir: &Path) -> Vec<(String, String)> {
    ["geoip.dat", "geosite.dat", "Country.mmdb", "ASN.mmdb"]
        .into_iter()
        .map(|f| {
            let status = match dir.join(f).metadata() {
                Ok(m) => format!(
                    "{:.1} MB  ·  {} 天前更新",
                    m.len() as f64 / 1048576.,
                    m.modified()
                        .ok()
                        .and_then(|d| d.elapsed().ok())
                        .unwrap_or_default()
                        .as_secs()
                        / 86400
                ),
                Err(_) => "未找到".into(),
            };
            (f.into(), status)
        })
        .collect()
}
pub fn test_core(exe: &Path, content: &str, geo: &Path) -> Result<()> {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("config.yaml");
    fs::write(&file, content)?;
    for f in ["geoip.dat", "geosite.dat", "Country.mmdb", "ASN.mmdb"] {
        let db = geo.join(f);
        if db.is_file() {
            fs::copy(db, tmp.path().join(f))?;
        }
    }
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .current_dir(tmp.path())
        .arg("-t")
        .arg("-d")
        .arg(tmp.path())
        .arg("-f")
        .arg(file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("无法启动所选 Mihomo 内核")?;
    for _ in 0..300 {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                "内核校验未通过，请检查节点参数、规则及外部资源路径"
            );
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    bail!("校验超过 30 秒，已停止")
}

pub fn save_overlay(path: &Path, s: &str) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("yaml") || s.eq_ignore_ascii_case("yml")),
        "请选择 YAML 文件"
    );
    ensure!(
        !path.try_exists()? && !path.is_symlink() && !protected(path),
        "请选择客户端目录外的新文件名"
    );
    export_new(path, s)
}
pub(crate) fn export_new(path: &Path, s: &str) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("目录无效")?)?;
    tmp.write_all(s.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}
