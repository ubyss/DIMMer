<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/icon-dark.svg">
  <img src="docs/icon-light.svg" width="112" alt="DIMMer">
</picture>

# DIMMer

Turn off, dim or recolor your RAM lighting from the Windows tray.<br>
Apague, regule ou mude a cor da luz da sua memória RAM pela bandeja do Windows.<br>
在 Windows 托盘中关闭、调暗内存灯光或更改其颜色。

**English** · [Português](README.pt-BR.md) · [简体中文](README.zh-CN.md)

<img src="docs/panel-on.png" width="508" alt="The DIMMer panel, shaped like a memory module, with a color field, presets and a brightness slider">

</div>

DIMMer is a small Windows app, written in Rust, that remembers how you want your RAM lights and applies that again every time you sign in.

It exists because [OpenRGB](https://openrgb.org) sometimes shows the RAM as off while the light is still on after boot. The manual fix is to nudge the brightness up and down. DIMMer does that for you.

## What it does

- Turns the RAM light on or off with one switch
- Picks any color, from a color field, 12 presets or a hex code
- Sets the brightness from 1 to 100%, including with the mouse wheel
- Restores your last choice at sign-in and after sleep
- Shows the current color in its tray icon

It only touches the RAM. Other OpenRGB devices are left alone. The interface is in Portuguese for now.

## Requirements

- Windows 10 or 11
- OpenRGB running, with its SDK server on the default port (6742)
- RAM that OpenRGB detects and that has a `Direct` mode with brightness

Tested with Kingston Fury DDR5, OpenRGB 1.1 and Windows 11. Other modules may work but have not been tested.

## Install

1. Download the `.zip` from the [latest release](https://github.com/ubyss/DIMMer/releases/latest) and extract it.
2. Open a terminal in the extracted folder and run:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

You can also just run `dimmer.exe`, but then it will not start with Windows. The app is not digitally signed, so Windows may show a warning.

### Build from source

To build it yourself, you need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools with a Windows SDK.

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

The script copies the app to `%USERPROFILE%\dimmer` and adds it to Startup and the Start menu. To uninstall, choose **Sair** (Quit) in the panel, then delete that folder and both `DIMMer` shortcuts.

## How it works

1. DIMMer connects to the OpenRGB SDK server on your own computer (`127.0.0.1:6742`). It makes no other connections.
2. It finds the memory modules and selects their `Direct` mode.
3. At sign-in, after sleep and when turning the light off, it sends a slightly different brightness first and then the final one. This makes OpenRGB resend the command even if it believes nothing changed.
4. It reads the state back from OpenRGB to check that the change was accepted, and retries if it was not.

Right after sign-in it waits up to 3 minutes for OpenRGB, then repeats the command twice. The RAM still lights up briefly during boot, before Windows can run any app.

| File | Role |
| --- | --- |
| `src/openrgb.rs` | OpenRGB SDK client |
| `src/painel.rs` | Panel layout, color logic, icon and tests |
| `src/tela.rs` | Software drawing |
| `src/main.rs` | Window, tray, input and background worker |

Settings are in `dimmer.cfg` and the log of the last run is in `dimmer.log`, both next to the app.

## Contributing

Contributions are welcome, especially reports from other RAM models and translations of the interface.

1. For a bug, open an issue with your RAM model, your OpenRGB version and the contents of `dimmer.log`.
2. For a large change, open an issue first so we can agree on the idea.
3. Fork the repository, create a branch and keep each pull request to one subject.
4. Run `cargo test` and try the change with real hardware if you can. Say in the pull request what you tested.

Names and comments in the code are in Portuguese. Issues and pull requests can be in English, Portuguese or Chinese. By contributing, you agree that your contribution is released under the same license as the project.

## License: no commercial use

**DIMMer may not be sold or used commercially.** It is available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- **Allowed:** using, studying, changing and sharing it for noncommercial purposes, keeping the license and the [notice](NOTICE).
- **Not allowed:** selling it, including it in a paid product or service, or any other commercial use.

This is a summary. The license text is what applies.

DIMMer is an independent project, not affiliated with OpenRGB or Kingston.
