//! Windows 本地安装的路径规则。主程序与实际游戏进程可以不同。
use crate::catalog::Game;
use std::path::{Path, PathBuf};

/// 官方国际服启动器在当前用户注册表写入的目录提示。宿主仍需核对目录与主程序。
pub const REGISTRY_HINTS: &[(&str, &str)] = &[(
    r"SOFTWARE\KuroGame\KRLauncher\Aki_G153_default_50004",
    "SingleLauncherInstallPath",
)];

pub const CLIENT: &str = "Client/Binaries/Win64/Client-Win64-Shipping.exe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installation<'a> {
    pub game: Game,
    pub root: &'a Path,
    /// 由外壳启动时，计时还应跟踪的进程。直接登记客户端时无需额外跟踪。
    client: Option<&'static Path>,
}

impl Installation<'_> {
    pub fn client_path(&self) -> Option<PathBuf> {
        self.client.map(|name| self.root.join(name))
    }

    pub fn screenshots(&self) -> PathBuf {
        match self.game {
            Game::WutheringWaves => self.root.join("Client/Saved/ScreenShot"),
        }
    }
}

/// 识别启动外壳，或带有游戏目录特征的客户端。通用的虚幻引擎文件名不能单独确定游戏。
pub fn identify(path: &Path) -> Option<Installation<'_>> {
    let game = Game::WutheringWaves;
    let name = path.file_name()?;
    if name.eq_ignore_ascii_case(game.executable())
        || name.eq_ignore_ascii_case("WutheringWaves.exe")
    {
        return Some(Installation {
            game,
            root: path.parent()?,
            client: Some(Path::new(CLIENT)),
        });
    }

    let mut root = path;
    for part in Path::new(CLIENT).iter().rev() {
        if !root.file_name()?.eq_ignore_ascii_case(part) {
            return None;
        }
        root = root.parent()?;
    }
    if !root.iter().any(|part| {
        [
            "Wuthering Waves Game",
            "Wuthering Waves",
            "WutheringWaves",
            "鸣潮",
        ]
        .iter()
        .any(|s| part.eq_ignore_ascii_case(s))
    }) {
        return None;
    }
    Some(Installation {
        game,
        root,
        client: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapper_and_client_share_one_installation() {
        for name in ["Wuthering Waves.exe", "WUTHERINGWAVES.EXE"] {
            let root = Path::new("games/Wuthering Waves Game");
            let exe = root.join(name);
            let install = identify(&exe).unwrap();
            assert_eq!(install.game.title(), "鸣潮");
            let client = install.client_path().unwrap();
            assert_eq!(client, root.join(CLIENT));
            let direct = identify(&client).unwrap();
            assert_eq!(direct.root, root);
            assert_eq!(direct.client_path(), None);
            assert_eq!(direct.screenshots(), install.screenshots());
            assert_eq!(direct.screenshots(), root.join("Client/Saved/ScreenShot"));
        }
    }

    #[test]
    fn client_requires_matching_layout_and_game_directory() {
        for path in [
            "Wuthering Waves Game/Client-Win64-Shipping.exe",
            "Other/Client/Binaries/Win64/Client-Win64-Shipping.exe",
            "Wuthering Waves Backup/Client/Binaries/Win64/Client-Win64-Shipping.exe",
            "Wuthering Waves.bat",
            "launcher.exe",
            "StarRail.exe",
        ] {
            assert!(identify(Path::new(path)).is_none(), "{path}");
        }
        let path = Path::new("鸣潮/client/Binaries/Win64/client-win64-shipping.EXE");
        assert_eq!(identify(path).unwrap().root, Path::new("鸣潮"));
    }
}
