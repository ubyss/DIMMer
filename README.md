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

DIMMer talks to the memory directly, through the [PawnIO](https://pawnio.eu) driver. It does not need OpenRGB or any other lighting app.

## What it does

- Turns the RAM light on or off with one switch
- Picks any color, from a color field, 12 presets or a hex code
- Sets the brightness from 1 to 100%, including with the mouse wheel
- Restores your last choice at sign-in and after sleep
- Shows the current color in its tray icon

It only touches the RAM. The interface is in Portuguese for now.

## Requirements

- Windows 10 or 11
- An AMD motherboard with the usual FCH SMBus (tested on X870)
- The [PawnIO](https://pawnio.eu) driver installed
- Kingston Fury DDR5 RGB memory, with no other brand mixed in

Tested with Kingston Fury DDR5 (KF552C40-32), an ASRock X870 Pro-A WiFi and Windows 11. Versions up to 0.3 worked through OpenRGB instead, and supported whatever RAM it supports.

## Install

1. Download the `.zip` from the [latest release](https://github.com/ubyss/DIMMer/releases/latest) and extract it.
2. Open a terminal in the extracted folder and run:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

Windows asks for administrator permission, because PawnIO only accepts administrators. The app is not digitally signed, so Windows may show a warning.

### Build from source

To build it yourself, you need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools with a Windows SDK. Also copy `SmbusPIIX4.bin` from the [PawnIO modules](https://github.com/namazso/PawnIO.Modules/releases) next to `install.ps1`.

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

The script copies the app to `C:\Program Files\DIMMer`, adds it to the Start menu and creates a `DIMMer` task in Task Scheduler that opens it at sign-in. To uninstall, choose **Sair** (Quit) in the panel, then delete that folder, the task and the shortcut.

## How it works

1. DIMMer checks in the SMBIOS table that all the memory is Kingston DDR5. It makes no network connections.
2. It loads the signed `SmbusPIIX4.bin` module into PawnIO and looks for the Fury lighting controller of each module on the SMBus.
3. It sends the color and brightness. At sign-in, after sleep and on each final choice it sends everything again, without assuming what the memory is showing.
4. It reads the mode and brightness back from the memory to check that the change was accepted, and retries if it was not.

Right after sign-in it keeps trying for up to 3 minutes, then repeats the command twice. The RAM still lights up briefly during boot, before Windows can run any app.

| File | Role |
| --- | --- |
| `src/ram.rs` | Kingston Fury DDR5 lighting protocol and tests |
| `src/pawnio.rs` | SMBus access through PawnIO |
| `src/painel.rs` | Panel layout, color logic, icon and tests |
| `src/tela.rs` | Software drawing |
| `src/main.rs` | Window, tray, input and background worker |

Settings are in `dimmer.cfg` and the log of the last run is in `dimmer.log`, both next to the app.

## Contributing

Contributions are welcome, especially reports from other RAM models and translations of the interface.

1. For a bug, open an issue with your RAM and motherboard models and the contents of `dimmer.log`.
2. For a large change, open an issue first so we can agree on the idea.
3. Fork the repository, create a branch and keep each pull request to one subject.
4. Run `cargo test` and try the change with real hardware if you can. Say in the pull request what you tested.

Names and comments in the code are in Portuguese. Issues and pull requests can be in English, Portuguese or Chinese. By contributing, you agree that your contribution is released under the same license as the project.

## License: no commercial use

**DIMMer may not be sold or used commercially.** It is available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- **Allowed:** using, studying, changing and sharing it for noncommercial purposes, keeping the license and the [notice](NOTICE).
- **Not allowed:** selling it, including it in a paid product or service, or any other commercial use.

This is a summary. The license text is what applies.

DIMMer is an independent project, not affiliated with Kingston, PawnIO or OpenRGB.
