//! The UI and each worker set their own language. Never translate user paths.
use serde::{Deserialize, Serialize};
use std::{cell::Cell, sync::OnceLock};

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    Zh,
    En,
}

thread_local! { static ENGLISH:Cell<bool>=const {Cell::new(false)}; }
impl Language {
    pub fn activate(self) {
        static SYSTEM: OnceLock<bool> = OnceLock::new();
        let english = match self {
            Self::System => *SYSTEM.get_or_init(|| {
                sys_locale::get_locale().is_some_and(|s| !s.to_ascii_lowercase().starts_with("zh"))
            }),
            Self::Zh => false,
            Self::En => true,
        };
        ENGLISH.set(english);
    }
}
pub fn english() -> bool {
    ENGLISH.get()
}
pub fn tr<'a>(zh: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { zh }
}
#[macro_export]
macro_rules! tf {
    ($zh:literal,$en:literal $(,$arg:expr)* $(,)?) => {
        if $crate::i18n::english(){format!($en $(,$arg)*)}else{format!($zh $(,$arg)*)}
    };
}
// Data returned by scanners keeps stable keys across live language changes.
pub fn status(value: &str) -> &str {
    if !english() {
        return value;
    }
    english_status(value)
}
fn english_status(value: &str) -> &str {
    match value {
        "扫描已取消" => "Scan canceled",
        "链接或非目录" => "Link or invalid directory",
        "无独立构建" => "No local build",
        "读取不完整" => "Partial scan",
        "自定义构建目录" => "Custom path",
        "本程序运行中" => "App in use",
        "缺少 Cargo 标记" => "No Cargo tag",
        "无构建配置" => "No profile",
        "下载的包" => "Downloads",
        "压缩包 · 下次构建可能重新下载" => {
            "Crate archives · Future builds may download them again"
        }
        "依赖源码" => "Sources",
        "已解包的 crate · 可从本地压缩包重新解压" => {
            "Extracted crates · Can be restored from local archives"
        }
        "注册表索引" => "Index",
        "版本元数据 · 再次解析依赖需要联网" => {
            "Version metadata · Resolving dependencies may require internet access"
        }
        "Git 检出副本" => "Git checkouts",
        "可能包含本地编辑 · 清理前请备份" => {
            "May contain edits · Back up changes first"
        }
        "Git 仓库" => "Git repositories",
        "裸仓库 · 使用 Git 依赖时需重新拉取" => {
            "Bare repositories · Git dependencies will need to be fetched again"
        }
        "锁文件异常" => "Invalid lock file",
        "目录正在使用，已跳过" => "Folder in use. Skipped.",
        "链接工具链" => "Linked",
        "默认工具链" => "Default",
        "正在使用" => "Active",
        "状态未知" => "Unknown",
        "目录覆盖" => "Override",
        "项目指定" => "Pinned",
        "可卸载" => "Removable",
        "未发现 Rustup 工具链目录" => "Rustup toolchains folder not found",
        "无法确认 Rustup 状态，已禁用卸载" => {
            "Rustup status unavailable. Uninstall disabled."
        }
        "缓存路径异常或包含链接" => "Invalid cache path or link",
        "缓存已变化，请重新扫描" => "Cache changed. Scan again.",
        "无法移除主机或受保护的目标平台" => {
            "Cannot remove a host or protected target"
        }
        "受保护或状态未知的工具链" => "Protected or unknown toolchain",
        other => other,
    }
}
/// Old versions stored plain text. Translate known event fields only. In
/// particular, never rewrite user-supplied directory names or OS diagnostics.
pub fn history(event: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let parts: Vec<_> = event.splitn(5, " · ").collect();
    if english() && parts.len() >= 3 {
        for (prefix, action) in [("自动清理 ", "Automatic"), ("手动清理 ", "Manual")] {
            if let Some(n) = parts[0]
                .strip_prefix(prefix)
                .and_then(|v| v.strip_suffix(" 个项目"))
                && let Some(size) = parts[1].strip_prefix("预计 ")
                && let Some(skipped) = parts[2].strip_prefix("跳过 ")
            {
                let mut result = format!(
                    "{action} cleanup · projects {n} · estimated {size} · skipped {skipped}"
                );
                for extra in parts.iter().skip(3) {
                    result.push_str(" · ");
                    result.push_str(extra)
                }
                return Cow::Owned(result);
            }
        }
    } else if !english() && parts.len() >= 4 {
        let action = match parts[0] {
            "Automatic cleanup" => Some("自动清理"),
            "Manual cleanup" => Some("手动清理"),
            _ => None,
        };
        if let Some(action) = action
            && let Some(n) = parts[1]
                .strip_prefix("projects ")
                .or_else(|| parts[1].strip_suffix(" projects"))
            && let Some(size) = parts[2].strip_prefix("estimated ")
            && let Some(skipped) = parts[3].strip_prefix("skipped ")
        {
            let mut result = format!("{action} {n} 个项目 · 预计 {size} · 跳过 {skipped}");
            if let Some(extra) = parts.get(4) {
                result.push_str(" · ");
                result.push_str(extra)
            }
            return Cow::Owned(result);
        }
    }
    for (zh, en) in [
        ("系统任务已注册", "Scheduled task registered"),
        ("系统任务已移除", "Scheduled task removed"),
    ] {
        if event == zh || event == en {
            return Cow::Borrowed(tr(zh, en));
        }
    }
    for (zh, en) in [("已卸载 ", "Uninstalled "), ("未完成 · ", "Incomplete · ")] {
        if let Some(rest) = event.strip_prefix(zh).or_else(|| event.strip_prefix(en)) {
            return Cow::Owned(format!("{}{rest}", tr(zh, en)));
        }
    }
    if english()
        && let Some((name, target)) = event
            .strip_prefix("已移除 ")
            .and_then(|v| v.split_once(" 的 "))
    {
        return Cow::Owned(format!("Removed {target} from {name}"));
    }
    if !english()
        && let Some((target, name)) = event
            .strip_prefix("Removed ")
            .and_then(|v| v.split_once(" from "))
    {
        return Cow::Owned(format!("已移除 {name} 的 {target}"));
    }
    if let Some(name) = parts[0]
        .strip_prefix("已清理 ")
        .or_else(|| parts[0].strip_prefix("Cleaned "))
        && let Some(size) = parts.get(1)
    {
        for (_, zh, _) in crate::global::CACHES {
            let en = english_status(zh);
            if name == zh || name == en {
                return Cow::Owned(tf!("已清理 {} · {}", "Cleaned {} · {}", tr(zh, en), size));
            }
        }
    }
    Cow::Borrowed(event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, DAY, Level, PRESETS, Project};
    #[test]
    fn presets_choose_the_highest_valid_tier() {
        let now = 365 * DAY;
        let mut c = Config::default();
        assert_eq!(c.days, PRESETS[1]);
        assert!(!c.auto && !c.auto_update);
        for preset in PRESETS {
            c.days = preset;
            let mut p = Project {
                parts: [1, 2, 4, 8],
                ..Default::default()
            };
            for (tier, days) in preset.into_iter().enumerate() {
                p.updated = now - days * DAY;
                assert_eq!(c.rule(&p, now), Some(Level::ALL[tier]));
                p.updated += 1;
                assert_eq!(c.rule(&p, now), tier.checked_sub(1).map(|i| Level::ALL[i]));
            }
        }
    }
    #[test]
    fn default_and_legacy_configs() {
        let c: Config = serde_json::from_str(r#"{"days":[9,16,40]}"#).unwrap();
        assert_eq!(c.language, Language::System);
        assert_eq!(c.days, [9, 16, 40]);
        assert!(!c.auto_update);
        let c: Config = serde_json::from_str(r#"{"language":"en","auto_update":true}"#).unwrap();
        c.language.activate();
        assert!(c.auto_update);
        assert_eq!(Level::Incremental.name(), "Incremental");
        Language::Zh.activate();
        assert_eq!(Level::Incremental.name(), "增量缓存");
    }

    #[test]
    fn legacy_records_are_translated_without_rewriting_paths() {
        let zh = "手动清理 1 个项目 · 预计 2 GiB · 跳过 1 · /Projects/手动清理 abc";
        Language::En.activate();
        let en = history(zh);
        assert_eq!(
            en,
            "Manual cleanup · projects 1 · estimated 2 GiB · skipped 1 · /Projects/手动清理 abc"
        );
        Language::Zh.activate();
        assert_eq!(history(&en), zh);
    }
}
