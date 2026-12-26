# ninix-kuro-sdk

用于识别《鸣潮》本机安装的非官方 Rust 库。提供游戏目录、进程与截图路径规则，供启动器或本地工具调用。

## 快速开始

使用 Rust 1.88 或更高版本，将本仓库放在应用项目旁，在应用的 `Cargo.toml` 中添加依赖。

```toml
[dependencies]
ninix-kuro-sdk = { path = "../ninix-kuro-sdk" }
```

以下示例只处理路径，无需安装游戏。

```rust
use ninix_kuro_sdk::install::identify;
use std::path::Path;

fn main() {
    let path = Path::new("Games/Wuthering Waves Game/Wuthering Waves.exe");
    let game = identify(path).unwrap();
    println!("{} 截图目录为 {}", game.game.title(), game.screenshots().display());
    if let Some(client) = game.client_path() {
        println!("还可跟踪 {}", client.display());
    }
}
```

## 接入说明

- `catalog::Game::ALL` 提供已支持的游戏。按主程序完整路径区分同一游戏的多份安装。
- `install::REGISTRY_HINTS` 列出国际服启动器在 Windows 当前用户下的注册表键和值名。应用负责读取并检查目录。
- `install::identify` 识别启动外壳与标准目录中的客户端。匹配结果只用于分类，应用需自行验证文件、确认添加与启动。

## 开发与许可

在仓库根目录运行 `cargo test --locked`。测试无需联网或真实游戏数据。

使用 [GNU GPL 第 3 版](LICENSE)（GPL-3.0-only）。第三方归属见 [NOTICE](NOTICE) 和 [Starward 许可](LICENSE-Starward)。
