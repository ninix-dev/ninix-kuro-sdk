//! 《鸣潮》官方启动器公开资源。仅允许从已知的启动器和素材站点读取内容。
use anyhow::{Context, Result, ensure};
use serde_json::Value;

pub const ICON: &str = "https://mc.kurogames.com/favicon.ico";
const CN: &str = "10003_oLNgHF1CESo51DGHN2odtp40e3oI1HfZ/G152/official";
const GLOBAL: &str = "50004_P7xcUZnEr1AXIGON25E6KjpOgTlVrg6e/G153/official";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Server {
    China,
    Global,
}

impl Server {
    pub fn from_biz(key: &str) -> Option<Self> {
        match key {
            "wuwa_cn" => Some(Self::China),
            "wuwa_global" => Some(Self::Global),
            _ => None,
        }
    }

    pub fn biz(self) -> &'static str {
        match self {
            Self::China => "wuwa_cn",
            Self::Global => "wuwa_global",
        }
    }

    pub fn app_id(self) -> &'static str {
        match self {
            Self::China => "10003",
            Self::Global => "50004",
        }
    }

    fn route(self) -> &'static str {
        match self {
            Self::China => CN,
            Self::Global => GLOBAL,
        }
    }

    fn base(self) -> &'static str {
        match self {
            Self::China => "https://prod-cn-alicdn-gamestarter.kurogame.com/launcher",
            Self::Global => "https://prod-alicdn-gamestarter.kurogame.com/launcher",
        }
    }

    pub fn index(self) -> String {
        format!("{}/game/{}/index.json", self.base(), self.route())
    }

    pub fn information(self) -> String {
        format!(
            "{}/app/{}/information/zh-Hans.json",
            self.base(),
            self.route()
        )
    }

    pub fn background(self, index: &[u8]) -> Result<String> {
        let data: Value = serde_json::from_slice(index)?;
        let key = data["config"]["functionCode"]["background"]
            .as_str()
            .context("没有背景配置")?;
        ensure!(
            (1..=128).contains(&key.len())
                && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "背景标识无效"
        );
        Ok(format!(
            "{}/game/{}/background/{key}/zh-Hans.json",
            self.base(),
            self.route()
        ))
    }

    pub(crate) fn cdns(self) -> &'static [&'static str] {
        match self {
            Self::China => &[
                "pcdownload-aliyun.aki-game.com",
                "pcdownload-qcloud.aki-game.com",
                "pcdownload-huoshan.aki-game.com",
            ],
            Self::Global => &[
                "hw-pcdownload-qcloud.aki-game.net",
                "pcdownload-huoshan.aki-game.net",
                "hw-pcdownload-akamai.aki-game.net",
                "hw-pcdownload-aws.aki-game.net",
            ],
        }
    }
}

pub fn media_ext(url: &str, video: bool) -> Option<&str> {
    if !video && url == ICON {
        return Some("ico");
    }
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    if url.len() > 4096
        || path.contains("..")
        || !path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))
    {
        return None;
    }
    let community =
        !video && host == "prod-alicdn-community.kurobbs.com" && path.starts_with("window/");
    let game = [Server::China, Server::Global]
        .iter()
        .any(|s| s.cdns().contains(&host))
        && path.starts_with("launcher/game/")
        && path.contains("/assets/");
    if !community && !game {
        return None;
    }
    let ext = path.rsplit_once('.')?.1;
    match (video, ext) {
        (false, "jpg" | "jpeg" | "webp" | "png") | (true, "mp4" | "webm") => Some(ext),
        _ => None,
    }
}

#[derive(Debug)]
pub struct Article {
    pub category: &'static str,
    pub title: String,
    pub date: String,
    pub link: String,
}

#[derive(Debug)]
pub struct Slide {
    pub title: String,
    pub image: String,
    pub link: String,
}

#[derive(Debug)]
pub struct News {
    pub posts: Vec<Article>,
    pub slides: Vec<Slide>,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim()
}

fn link(v: &Value) -> Option<String> {
    let s = text(v);
    let (host, _) = s.strip_prefix("https://")?.split_once('/')?;
    (host.contains('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        && !s
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\'))
    .then(|| s.into())
}

pub fn news(bytes: &[u8]) -> Result<News> {
    let v: Value = serde_json::from_slice(bytes)?;
    let mut posts = vec![];
    for (key, category) in [("notice", "公告"), ("activity", "活动"), ("news", "资讯")] {
        let group = &v["guidance"][key];
        if group["functionSwitch"] != 1 {
            continue;
        }
        for item in group["contents"].as_array().into_iter().flatten().take(32) {
            let title = text(&item["content"]);
            if !title.is_empty()
                && let Some(link) = link(&item["jumpUrl"])
            {
                posts.push(Article {
                    category,
                    title: title.into(),
                    date: text(&item["time"]).into(),
                    link,
                });
            }
        }
    }
    let slides = v["slideshow"]
        .as_array()
        .into_iter()
        .flatten()
        .take(20)
        .filter_map(|item| {
            let image = text(&item["url"]);
            media_ext(image, false)?;
            Some(Slide {
                image: image.into(),
                title: text(&item["carouselNotes"]).into(),
                link: link(&item["jumpUrl"]).unwrap_or_default(),
            })
        })
        .collect();
    Ok(News { posts, slides })
}

#[derive(Debug)]
pub struct Background {
    pub poster: String,
    pub video: Option<String>,
    pub slogan: Option<String>,
}

pub fn background(bytes: &[u8]) -> Result<Background> {
    let v: Value = serde_json::from_slice(bytes)?;
    ensure!(v["functionSwitch"] == 1, "启动器背景未开放");
    let file = text(&v["backgroundFile"]);
    let video = media_ext(file, true).map(|_| file.into());
    let poster = if media_ext(file, false).is_some() {
        file
    } else {
        text(&v["firstFrameImage"])
    };
    media_ext(poster, false).context("没有可用的背景图")?;
    let slogan = text(&v["slogan"]);
    Ok(Background {
        poster: poster.into(),
        video,
        slogan: media_ext(slogan, false).map(|_| slogan.into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn content_filters_disabled_groups_and_untrusted_media() {
        let v = serde_json::json!({"guidance":{"notice":{"functionSwitch":1,"contents":[{"content":"示例","jumpUrl":"https://www.kurobbs.com/mc/post/1","time":"01-02"},{"content":"跳转","jumpUrl":"file:///x"}]},"news":{"functionSwitch":0,"contents":[{"content":"无效","jumpUrl":"https://www.kurobbs.com/"}]}}});
        let feed = news(v.to_string().as_bytes()).unwrap();
        assert_eq!(feed.posts.len(), 1);
        assert_eq!(feed.posts[0].category, "公告");
        let base = "https://pcdownload-qcloud.aki-game.com/launcher/game/10003/G152/official/assets/background/";
        let bg = serde_json::json!({"functionSwitch":1,"backgroundFile":format!("{base}x.mp4"),"firstFrameImage":format!("{base}x.webp"),"slogan":"https://example.invalid/x.png"});
        let group = background(bg.to_string().as_bytes()).unwrap();
        assert!(group.video.is_some() && group.slogan.is_none());
        assert!(media_ext(&format!("{base}../x.webp"), false).is_none());
        assert!(
            Server::China
                .background(br#"{"config":{"functionCode":{"background":"../../x"}}}"#)
                .is_err()
        );
    }
}
