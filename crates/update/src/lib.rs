//! Desktop updates. Only a signed manifest for the stable channel may select a release.
//! Never execute downloaded files as a verification step or accept a URL from a manifest.
use ring::{digest, signature};
use rustspace_domain::{i18n::tr, tf};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};
use tempfile::NamedTempFile;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const BASE: &str = "https://github.com/luo1227/rustspace/releases";
const KEY: &[u8; 32] = include_bytes!("release.pub");
const MAX_SIZE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Debug, Deserialize)]
struct Manifest {
    project: String,
    channel: String,
    version: String,
    files: BTreeMap<String, Asset>,
}
#[derive(Debug, Deserialize, Clone)]
struct Asset {
    size: u64,
    sha256: String,
}
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    name: &'static str,
    file: Asset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unsupported,
    Network,
    Manifest,
    Signature,
    Integrity,
    Write,
    Changed,
    Bundle,
}
impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Unsupported => tr(
                "暂不支持此平台的自动更新。",
                "Automatic updates are unavailable for this platform.",
            ),
            Self::Network => tr(
                "无法访问 GitHub Releases，请检查网络后重试。",
                "Cannot reach GitHub Releases. Check your connection and retry.",
            ),
            Self::Manifest => tr(
                "更新清单无效或缺少此平台的文件。",
                "Invalid manifest or missing platform build.",
            ),
            Self::Signature => tr(
                "发布签名校验失败，已停止更新。",
                "Release signature failed. Update stopped.",
            ),
            Self::Integrity => tr(
                "文件大小或摘要不符，已停止更新。",
                "Size or digest mismatch. Update stopped.",
            ),
            Self::Write => tr(
                "无法写入程序目录。请移到可写目录或手动更新。",
                "Cannot write to the app folder. Move it or update manually.",
            ),
            Self::Changed => tr(
                "本地程序已变化，请重新启动。",
                "The local executable changed. Restart RustSpace.",
            ),
            Self::Bundle => tr(
                "请从 GitHub 下载独立可执行文件后再启用自动更新。",
                "Use the standalone executable from GitHub for self-updates.",
            ),
        }
    }
}
type Result<T> = std::result::Result<T, Failure>;
fn target() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Ok("RustSpace-macOS-arm64"),
        ("windows", "x86_64") => Ok("RustSpace-Windows-x64.exe"),
        ("linux", "x86_64") => Ok("RustSpace-Linux-x64"),
        _ => Err(Failure::Unsupported),
    }
}
fn version(text: &str) -> Result<[u32; 3]> {
    let mut out = [0; 3];
    let mut parts = text.split('.');
    for value in &mut out {
        let piece = parts.next().ok_or(Failure::Manifest)?;
        *value = piece.parse().map_err(|_| Failure::Manifest)?;
        if value.to_string() != piece {
            return Err(Failure::Manifest);
        }
    }
    if parts.next().is_some() {
        return Err(Failure::Manifest);
    }
    Ok(out)
}
fn decode<const N: usize>(s: &str) -> Result<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return Err(Failure::Manifest);
    }
    let mut out = [0; N];
    for (i, v) in out.iter_mut().enumerate() {
        *v = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| Failure::Manifest)?;
    }
    Ok(out)
}
fn parse(body: &[u8], key: &[u8], name: &'static str) -> Result<Release> {
    let envelope: Envelope = serde_json::from_slice(body).map_err(|_| Failure::Manifest)?;
    let sig = decode::<64>(&envelope.signature).map_err(|_| Failure::Signature)?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(envelope.payload.as_bytes(), &sig)
        .map_err(|_| Failure::Signature)?;
    let mut manifest: Manifest =
        serde_json::from_str(&envelope.payload).map_err(|_| Failure::Manifest)?;
    if manifest.project != "luo1227/rustspace" || manifest.channel != "stable" {
        return Err(Failure::Manifest);
    }
    version(&manifest.version)?;
    let file = manifest.files.remove(name).ok_or(Failure::Manifest)?;
    decode::<32>(&file.sha256)?;
    if !(1..=MAX_SIZE).contains(&file.size) {
        return Err(Failure::Manifest);
    }
    Ok(Release {
        version: manifest.version,
        name,
        file,
    })
}
fn fetch(path: &str) -> Result<impl Read> {
    // Keep the same embedded TLS provider on all desktop targets.
    #[allow(deprecated)]
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    let config = ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(90)))
        .user_agent(concat!("RustSpace/", env!("CARGO_PKG_VERSION")))
        .build();
    let agent: ureq::Agent = config.into();
    let resp = agent
        .get(format!("{BASE}/{path}"))
        .call()
        .map_err(|_| Failure::Network)?;
    if resp.status() != 200 {
        return Err(Failure::Network);
    }
    Ok(resp.into_body().into_reader())
}
pub fn latest() -> Result<Release> {
    let name = target()?;
    let mut bytes = Vec::new();
    fetch("latest/download/update.json")?
        .take(32769)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Network)?;
    if bytes.len() > 32768 {
        return Err(Failure::Manifest);
    }
    parse(&bytes, KEY, name)
}
fn hash(mut src: impl Read, mut dst: impl Write, limit: u64) -> Result<(u64, digest::Digest)> {
    let mut ctx = digest::Context::new(&digest::SHA256);
    let mut buf = [0; 32768];
    let mut count = 0;
    loop {
        let n = src.read(&mut buf).map_err(|_| Failure::Network)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > limit {
            return Err(Failure::Integrity);
        }
        ctx.update(&buf[..n]);
        dst.write_all(&buf[..n]).map_err(|_| Failure::Write)?;
    }
    Ok((count, ctx.finish()))
}
impl Release {
    pub fn newer(&self) -> bool {
        version(&self.version).is_ok_and(|v| version(VERSION).is_ok_and(|local| v > local))
    }
    fn stage(&self, body: impl Read, dir: &Path) -> Result<NamedTempFile> {
        let mut tmp = tempfile::Builder::new()
            .prefix(".rustspace-update-")
            .tempfile_in(dir)
            .map_err(|_| Failure::Write)?;
        let (n, sha) = hash(body, &mut tmp, self.file.size)?;
        if n != self.file.size || sha.as_ref() != decode::<32>(&self.file.sha256)? {
            return Err(Failure::Integrity);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o755))
                .map_err(|_| Failure::Write)?;
        }
        tmp.as_file().sync_all().map_err(|_| Failure::Write)?;
        Ok(tmp)
    }
    fn download(&self, dir: &Path) -> Result<NamedTempFile> {
        self.stage(
            fetch(&format!("download/v{}/{}", self.version, self.name))?,
            dir,
        )
    }
    pub fn install(&self) -> Result<()> {
        if !self.newer() {
            return Err(Failure::Changed);
        }
        let exe = env::current_exe().map_err(|_| Failure::Write)?;
        if exe
            .ancestors()
            .any(|p| p.extension().is_some_and(|s| s == "app"))
        {
            return Err(Failure::Bundle);
        }
        let dir = exe.parent().ok_or(Failure::Write)?;
        let before = fs::symlink_metadata(&exe).map_err(|_| Failure::Write)?;
        if !before.is_file() {
            return Err(Failure::Changed);
        }
        let candidate = self.download(dir)?;
        let after = fs::symlink_metadata(&exe).map_err(|_| Failure::Changed)?;
        if !after.is_file()
            || after.len() != before.len()
            || before.modified().ok() != after.modified().ok()
        {
            return Err(Failure::Changed);
        }
        #[cfg(windows)]
        {
            let path = candidate.into_temp_path();
            self_replace::self_replace(&path).map_err(|_| Failure::Write)?;
        }
        #[cfg(not(windows))]
        {
            candidate.persist(&exe).map_err(|_| Failure::Write)?;
        }
        Ok(())
    }
}
pub fn check_only(verify: bool) -> io::Result<()> {
    let run = || -> Result<()> {
        let r = latest()?;
        println!(
            "{}",
            tf!(
                "当前 {} · GitHub 正式版 {}",
                "Current {} · GitHub stable {}",
                VERSION,
                r.version
            )
        );
        if verify {
            let dir = tempfile::tempdir().map_err(|_| Failure::Write)?;
            let _file = r.download(dir.path())?;
            println!(
                "{}",
                tr(
                    "签名和程序摘要验证通过",
                    "Release signature and binary digest verified"
                )
            );
        }
        Ok(())
    };
    run().map_err(|e| io::Error::other(e.message()))
}

#[cfg(test)]
#[test]
#[ignore = "uses the public GitHub HTTPS endpoint"]
fn github_transport() {
    let mut text = String::new();
    fetch("latest/download/SHA256SUMS")
        .unwrap()
        .take(16384)
        .read_to_string(&mut text)
        .unwrap();
    assert!(text.contains("RustSpace"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    fn sample() -> (Vec<u8>, Vec<u8>) {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
        let payload=json!({"project":"luo1227/rustspace","channel":"stable","version":"1.10.0","files":{"test":{"size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}}}).to_string();
        let sig = pair
            .sign(payload.as_bytes())
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        (
            json!({"payload":payload,"signature":sig})
                .to_string()
                .into_bytes(),
            pair.public_key().as_ref().to_vec(),
        )
    }
    #[test]
    fn stable_only() {
        assert!(version("1.10.0").unwrap() > version("1.9.9").unwrap());
        for s in [
            "1.2",
            "1.2.3-beta",
            "v1.2.3",
            "1.2.3/../",
            "1.2.3.4",
            "01.2.3",
        ] {
            assert!(version(s).is_err())
        }
        let (bytes, key) = sample();
        let mut r = parse(&bytes, &key, "test").unwrap();
        assert!(r.newer());
        r.version = VERSION.into();
        assert!(!r.newer());
        r.version = "0.0.1".into();
        assert!(!r.newer());
        assert!(parse(&bytes, &key, "other").is_err());
    }
    #[test]
    fn signature_and_download() {
        let (bytes, key) = sample();
        assert_eq!(parse(&bytes, KEY, "test").unwrap_err(), Failure::Signature);
        let changed = String::from_utf8(bytes.clone())
            .unwrap()
            .replace("1.10.0", "2.10.0");
        assert_eq!(
            parse(changed.as_bytes(), &key, "test").unwrap_err(),
            Failure::Signature
        );
        let r = parse(&bytes, &key, "test").unwrap();
        let dir = tempfile::tempdir().unwrap();
        for bad in ["ab", "abcd", "bac"] {
            assert_eq!(
                r.stage(bad.as_bytes(), dir.path()).unwrap_err(),
                Failure::Integrity
            );
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        }
        let path = dir.path().join("test");
        fs::write(&path, b"old").unwrap();
        r.stage("abc".as_bytes(), dir.path())
            .unwrap()
            .persist(&path)
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), b"abc");
    }
    #[test]
    #[ignore = "uses only the published signed update manifest and release assets"]
    fn public_channel() {
        check_only(true).unwrap()
    }
}
