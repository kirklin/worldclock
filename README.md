<p align="center">
  <img src="slides/out/01-banner-en.png" alt="World Clock: the time in Los Angeles, São Paulo and London, with the hour when all of them are at work">
</p>

<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

# World Clock

World Clock is a macOS menu bar app for people who work across time zones. It shows the time in the cities you choose, and tells you when everyone is at work.

## Features

- **Several cities in the menu bar.** If they don't fit, it shows fewer, or just an icon.
- **One timeline for every city.** Drag it to see what 3 p.m. here means everywhere else, then copy the result as text.
- **Shared working hours.** Each city's bar marks working hours, waking hours and night. The hours when everyone is at work are listed below, based on the working hours you set and each country's weekend.
- **Clock change notices.** You see daylight saving changes up to 14 days ahead.
- **Search by city, country or offset.** `Tokyo`, `东京`, `dongjing`, `Japan`, `NYC` and `UTC+8` all work.
- **Your own list.** Rename cities, drag to reorder them, and undo a removal.
- **Keyboard and VoiceOver.** You can also set a shortcut that opens the panel from any app.
- **Private.** There is no account and no network access. Settings stay on your Mac.

The app is in English or Chinese, following your system language.

## Install

You need a Mac with Apple silicon and macOS 13 or later.

```bash
brew install --cask kirklin/tap/worldclock
```

The app is not notarized by Apple, because that needs a paid developer account. The Homebrew cask removes the quarantine flag after installing, so macOS opens the app without a warning. If you would rather not rely on that, build it yourself.

### Build from source

You need the latest stable Rust, Node.js 22.18 or later, and Xcode 26 or later.

```bash
git clone https://github.com/kirklin/worldclock.git
cd worldclock
node scripts/bundle.ts
open "dist/build.noindex/World Clock.app"
```

To keep it, move `World Clock.app` to your Applications folder.

## Keyboard shortcuts

These work in the panel while the search field is empty.

| Key | Action |
| --- | --- |
| `↑` `↓` | Select a city |
| `Return` | Show or hide the selected city in the menu bar |
| `←` `→` | Move 15 minutes. Add `⇧` for 1 hour, `⌘` for 1 day |
| `⌘C` | Copy the time in every city |
| `⌘R` | Rename the selected city |
| `⌘↑` `⌘↓` | Move the selected city up or down |
| `Delete` | Remove the selected city |
| `⌘Z` | Undo the removal |
| `Esc` | Go back to now, then close the panel |
| `⌘,` | Open settings |

## Development

The app is written in Rust with [GPUI](https://www.gpui.rs).

```bash
cargo test
```

`tests/ui.rs` opens the real panel on your screen. Don't switch apps while it runs.

`node scripts/bundle.ts` signs the app for your own Mac only. To share it, set `CODESIGN_IDENTITY` to your Developer ID certificate and `NOTARY_PROFILE` to a `notarytool` keychain profile.

## License

[MIT](LICENSE) © 2026 Kirk Lin
