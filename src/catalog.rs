//! 游戏标识与安装位置、区服独立。

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Game {
    WutheringWaves,
}

impl Game {
    pub const ALL: [Self; 1] = [Self::WutheringWaves];

    pub const fn title(self) -> &'static str {
        match self {
            Self::WutheringWaves => "鸣潮",
        }
    }

    pub const fn executable(self) -> &'static str {
        match self {
            Self::WutheringWaves => "Wuthering Waves.exe",
        }
    }
}
