<p align="center">
  <img src="slides/out/01-banner.png" alt="World Clock：显示伦敦、迪拜和新加坡的时间，并找出大家都在上班的时段">
</p>

<p align="center"><a href="README.md">English</a> | 简体中文</p>

# World Clock

World Clock 是一个 macOS 菜单栏应用，给跨时区工作的人用。它显示你选的城市现在几点，也告诉你大家什么时候都在上班。

## 功能

- **菜单栏放多个城市。** 位置不够时会少显示几个，再不够就只显示一个图标。
- **一条时间轴换算所有城市。** 拖一下，就知道这里的下午三点在别处是几点，结果可以拷贝成文字。
- **共同工作时间。** 每个城市的色带标出工作时间、清醒时间和夜晚，下方列出大家都在上班的时段。它按你设置的上下班时间和每个国家的周末计算。
- **夏令时提醒。** 夏令时开始或结束前 14 天，面板里会提示。
- **按城市、国家或时差搜索。** `东京`、`dongjing`、`Tokyo`、`日本`、`NYC`、`UTC+8` 都可以。
- **整理列表。** 城市可以改名、拖动排序，移除后能撤销。
- **支持键盘和旁白。** 还可以设置一个快捷键，在任何应用里打开面板。
- **不收集数据。** 没有账号，不联网，设置只保存在你的 Mac 上。

界面有中文和英文，跟随系统语言。

## 安装

需要 Apple 芯片的 Mac 和 macOS 13 或更高版本。

```bash
brew install --cask kirklin/tap/worldclock
```

应用没有经过 Apple 公证，因为公证需要付费的开发者账号。Homebrew 安装后会去掉隔离标记，所以打开时不会被 macOS 拦住。如果你不想这样，可以自己构建。

### 从源代码构建

需要最新稳定版 Rust、Node.js 22.18 或更高版本，以及 Xcode 26 或更高版本。

```bash
git clone https://github.com/kirklin/worldclock.git
cd worldclock
node scripts/bundle.ts
open "dist/build.noindex/World Clock.app"
```

想长期使用，把 `World Clock.app` 移到「应用程序」文件夹。

## 键盘快捷键

在面板里使用，搜索框要是空的。

| 按键 | 作用 |
| --- | --- |
| `↑` `↓` | 选择城市 |
| `Return` | 在菜单栏显示或隐藏选中的城市 |
| `←` `→` | 移动 15 分钟，加 `⇧` 是 1 小时，加 `⌘` 是 1 天 |
| `⌘C` | 拷贝所有城市的时间 |
| `⌘R` | 给选中的城市改名 |
| `⌘↑` `⌘↓` | 上移或下移选中的城市 |
| `Delete` | 移除选中的城市 |
| `⌘Z` | 撤销移除 |
| `Esc` | 先回到现在，再按一次关闭面板 |
| `⌘,` | 打开设置 |

## 开发

应用用 Rust 和 [GPUI](https://www.gpui.rs) 编写。

```bash
cargo test
```

`tests/ui.rs` 会在屏幕上打开真实的面板，运行时不要切换应用。

`node scripts/bundle.ts` 的签名只适合在自己的 Mac 上使用。要分享给别人，把 `CODESIGN_IDENTITY` 设为你的 Developer ID 证书，把 `NOTARY_PROFILE` 设为 `notarytool` 的钥匙串配置。

## 许可证

[MIT](LICENSE) © 2026 Kirk Lin
