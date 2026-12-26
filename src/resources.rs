//! 《鸣潮》版本、画质分级和完整文件清单。索引与文件均按官方 MD5 校验。
use crate::{catalog::Game, install::CLIENT, launcher::Server};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

pub const VERSION_FILE: &str = "launcherDownloadConfig.json";
pub const TIERS: [&str; 3] = ["HD", "SD", "UHD"];

/// 只接受官方启动器的两个正式服。渠道不明时不能按国服写入。
pub fn installed(data: &str) -> Result<(Server, String)> {
    let v: Value = serde_json::from_str(data.trim_start_matches('\u{feff}'))?;
    let server = [Server::China, Server::Global]
        .into_iter()
        .find(|s| v["appId"] == s.app_id())
        .context("鸣潮区服或渠道不受支持")?;
    let version = v["version"]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("无法读取鸣潮版本")?;
    Ok((server, version.into()))
}

pub fn version_file(server: Server, version: &str, previous: Option<&str>) -> Result<Vec<u8>> {
    let mut v = if let Some(data) = previous {
        ensure!(installed(data)?.0 == server, "鸣潮区服已变化");
        serde_json::from_str(data.trim_start_matches('\u{feff}'))?
    } else {
        json!({"appId":server.app_id(),"reUseVersion":"","state":""})
    };
    v["version"] = json!(version);
    v["isPreDownload"] = json!(false);
    Ok(serde_json::to_vec(&v)?)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub version: String,
    pub index_file: String,
    pub index_file_md5: String,
    pub base_url: String,
    pub size: u64,
    #[serde(default)]
    patch_config: Vec<Patch>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Patch {
    version: String,
    index_file: String,
    index_file_md5: String,
}

#[derive(Debug)]
pub struct Release {
    pub cdns: Vec<String>,
    pub version: String,
    pub packs: Vec<Pack>,
    prefix: String,
}

fn hash(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn relative(s: &str) -> bool {
    s.len() <= 512
        && s.split('/').all(|part| {
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" ._-@".contains(&c))
        })
}

pub fn release(server: Server, data: &[u8], tiers: &[&str]) -> Result<Release> {
    let v: Value = serde_json::from_slice(data)?;
    let cdns: Vec<_> = v["cdnList"]
        .as_array()
        .context("缺少下载站点")?
        .iter()
        .filter_map(|item| {
            let url = item["url"].as_str()?;
            let host = url.strip_prefix("https://")?.strip_suffix('/')?;
            server.cdns().contains(&host).then(|| url.to_string())
        })
        .collect();
    ensure!(!cdns.is_empty(), "没有可用的官方站点");
    let mut packs = Vec::new();
    let mut seen = HashSet::new();
    let game = match server {
        Server::China => "G152",
        Server::Global => "G153",
    };
    let prefix = format!("launcher/game/{game}/{}/", server.app_id());
    for &tier in tiers {
        ensure!(TIERS.contains(&tier), "画质档位无效");
        let names = v["bundles"][tier]["resourcePacks"]
            .as_array()
            .context("当前版本未提供已选画质")?;
        ensure!(
            names
                .iter()
                .any(|n| n.as_str().is_some_and(|s| s.eq_ignore_ascii_case(tier))),
            "画质资源不完整"
        );
        for name in names {
            let key = name.as_str().context("无效的资源包")?;
            if !seen.insert(key) {
                continue;
            }
            let pack: Pack = serde_json::from_value(v["resourcePacks"][key].clone())?;
            ensure!(
                pack.index_file.starts_with(&prefix)
                    && pack.base_url.starts_with(&prefix)
                    && relative(&pack.index_file)
                    && pack.base_url.strip_suffix('/').is_some_and(relative)
                    && hash(&pack.index_file_md5)
                    && pack.size > 0,
                "无效的鸣潮资源包"
            );
            packs.push(pack);
        }
    }
    ensure!(seen.contains("common"), "缺少公共资源");
    let version = packs[0].version.clone();
    ensure!(
        !version.is_empty() && packs.iter().all(|p| p.version == version),
        "资源包版本不一致"
    );
    Ok(Release {
        cdns,
        version,
        packs,
        prefix,
    })
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Resource {
    pub dest: String,
    pub md5: String,
    pub size: u64,
}

#[derive(Debug)]
pub struct File {
    pub resource: Resource,
    pub remote: String,
}

/// 各画质档位共用一份公共包。忽略完全相同的重复项，拒绝冲突项。
impl Release {
    /// 仅返回官方要求清理、有原文件摘要且已不在目标清单中的游戏资源。
    /// 调用方必须在删除前比对本机大小、摘要并确认路径未被重定向。
    pub fn obsolete(
        &self,
        local: &str,
        current: &[File],
        mut fetch: impl FnMut(&str) -> Result<Vec<u8>>,
    ) -> Result<Vec<Resource>> {
        let retained: HashSet<_> = current
            .iter()
            .map(|f| f.resource.dest.to_ascii_lowercase())
            .collect();
        let mut obsolete = BTreeMap::new();
        for patch in self
            .packs
            .iter()
            .filter_map(|pack| pack.patch_config.iter().find(|p| p.version == local))
        {
            ensure!(
                patch.index_file.starts_with(&self.prefix)
                    && relative(&patch.index_file)
                    && hash(&patch.index_file_md5),
                "鸣潮更新清单路径无效"
            );
            let bytes = fetch(&patch.index_file)?;
            ensure!(
                format!("{:x}", md5::compute(&bytes)).eq_ignore_ascii_case(&patch.index_file_md5),
                "鸣潮更新清单校验失败"
            );
            let data: Value = serde_json::from_slice(&bytes)?;
            let removed: HashSet<_> = data["deleteFiles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            for file in data["groupInfos"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|g| g["srcFiles"].as_array().into_iter().flatten())
            {
                let Some(dest) = file["dest"].as_str() else {
                    continue;
                };
                if !removed.contains(dest) || retained.contains(&dest.to_ascii_lowercase()) {
                    continue;
                }
                let Some(digest) = file["md5"].as_str().filter(|s| hash(s)) else {
                    continue;
                };
                let Some(size) = file["size"].as_u64() else {
                    continue;
                };
                if relative(dest)
                    && (dest.starts_with("Client/Content/")
                        || dest.starts_with(&format!("Client/Saved/Resources/{local}/")))
                    && (dest.ends_with(".pak") || dest.ends_with(".sig"))
                {
                    obsolete.insert(
                        dest.to_ascii_lowercase(),
                        Resource {
                            dest: dest.into(),
                            md5: digest.into(),
                            size,
                        },
                    );
                }
            }
        }
        Ok(obsolete.into_values().collect())
    }

    pub fn files(&self, mut fetch: impl FnMut(&str) -> Result<Vec<u8>>) -> Result<Vec<File>> {
        #[derive(Deserialize)]
        struct Index {
            resource: Vec<Resource>,
        }
        let mut files: BTreeMap<String, File> = BTreeMap::new();
        for pack in &self.packs {
            let bytes = fetch(&pack.index_file)?;
            ensure!(
                format!("{:x}", md5::compute(&bytes)).eq_ignore_ascii_case(&pack.index_file_md5),
                "鸣潮文件索引校验失败"
            );
            let index: Index = serde_json::from_slice(&bytes)?;
            let mut size = 0_u64;
            for item in index.resource {
                let dest = &item.dest;
                ensure!(
                    relative(dest)
                        && (dest.starts_with("Engine/")
                            || dest.starts_with("Client/")
                            || dest == "ClearThirdParty.exe"
                            || dest == Game::WutheringWaves.executable())
                        && (!dest.to_ascii_lowercase().starts_with("client/saved/")
                            || dest.starts_with("Client/Saved/Resources/"))
                        && hash(&item.md5),
                    "鸣潮文件路径或校验值无效"
                );
                size = size.checked_add(item.size).context("文件清单过大")?;
                let key = dest.to_ascii_lowercase();
                if let Some(old) = files.get(&key) {
                    ensure!(old.resource == item, "鸣潮文件清单存在冲突");
                } else {
                    let remote = format!("{}{}", pack.base_url, dest.replace(' ', "%20"));
                    files.insert(
                        key,
                        File {
                            remote,
                            resource: item,
                        },
                    );
                }
            }
            ensure!(size == pack.size, "资源包大小与清单不符");
        }
        for path in [Game::WutheringWaves.executable(), CLIENT] {
            ensure!(
                files
                    .get(&path.to_ascii_lowercase())
                    .is_some_and(|f| f.resource.size > 0),
                "缺少鸣潮主程序"
            );
        }
        Ok(files.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_fields_and_rejects_other_channels() {
        let data = r#"{"version":"1.0.0","appId":"10003","extra":12,"isPreDownload":true}"#;
        let bytes = version_file(Server::China, "2.0.0", Some(data)).unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["extra"], 12);
        assert_eq!(v["isPreDownload"], false);
        assert!(version_file(Server::Global, "2.0.0", Some(data)).is_err());
        assert!(installed(&data.replace("10003", "10004")).is_err());
    }
    #[test]
    fn obsolete_excludes_current_unknown_and_unverified_files() {
        let path = "Client/Content/Paks/old.pak";
        let current = "Client/Content/Paks/still.pak";
        let unverified = "Client/Content/Paks/user.pak";
        let outside = "Client/Saved/SaveGames/user.pak";
        let digest = "f".repeat(32);
        let src = [path, current, outside].map(|dest| json!({"dest":dest,"md5":digest,"size":1}));
        let bytes=json!({"deleteFiles":[path,current,unverified,outside],"groupInfos":[{"srcFiles":src}]}).to_string().into_bytes();
        let base = "launcher/game/G152/10003/";
        let pack = json!({"version":"2.0.0","baseUrl":base,"indexFile":format!("{base}indexFile.json"),"indexFileMd5":digest,"size":1,"patchConfig":[{"version":"1.0.0","indexFile":format!("{base}old.json"),"indexFileMd5":format!("{:x}",md5::compute(&bytes))}]});
        let index = json!({"cdnList":[{"url":"https://pcdownload-aliyun.aki-game.com/"}],"resourcePacks":{"common":pack,"hd":pack},"bundles":{"HD":{"resourcePacks":["common","hd"]}}});
        let release = release(Server::China, index.to_string().as_bytes(), &["HD"]).unwrap();
        let keep = File {
            resource: Resource {
                dest: current.into(),
                size: 1,
                md5: digest.clone(),
            },
            remote: String::new(),
        };
        let old = release
            .obsolete("1.0.0", &[keep], |_| Ok(bytes.clone()))
            .unwrap();
        assert_eq!(
            old,
            vec![Resource {
                dest: path.into(),
                size: 1,
                md5: digest
            }]
        );
        assert!(release.obsolete("1.0.0", &[], |_| Ok(vec![])).is_err());
    }
    #[test]
    fn confines_paths_and_checks_index_before_parsing() {
        for path in [
            "/a", "a/../b", "a/./b", "a%2fb", "a:b", "a?b", "a./x", "a\\b",
        ] {
            assert!(!relative(path));
        }
        let base = "launcher/game/G152/10003/";
        let pack = json!({"version":"1.0.0","baseUrl":base,"indexFile":format!("{base}indexFile.json"),"indexFileMd5":"0".repeat(32),"size":42});
        let mut v = json!({"cdnList":[{"url":"https://example.invalid/"}],"resourcePacks":{"common":pack,"hd":pack},"bundles":{"HD":{"resourcePacks":["common","hd"]}}});
        let parse = |v: &Value| release(Server::China, v.to_string().as_bytes(), &["HD"]);
        assert!(parse(&v).is_err());
        v["cdnList"][0]["url"] = json!("https://pcdownload-aliyun.aki-game.com/");
        let r = parse(&v).unwrap();
        assert!(
            r.files(|_| Ok(vec![]))
                .unwrap_err()
                .to_string()
                .contains("校验失败")
        );
        v["resourcePacks"]["hd"]["baseUrl"] = json!(format!("{base}../"));
        assert!(parse(&v).is_err());
    }
}
