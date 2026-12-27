<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/icon-dark.svg">
  <img src="docs/icon-light.svg" width="112" alt="DIMMer">
</picture>

# DIMMer

在 Windows 托盘中关闭、调暗内存灯光或更改其颜色。

[English](README.md) · [Português](README.pt-BR.md) · **简体中文**

<img src="docs/panel-on.png" width="508" alt="DIMMer 面板，外形像一根内存条，带有取色区、预设颜色和亮度滑块">

</div>

DIMMer 是一款用 Rust 编写的 Windows 小工具。它会记住你想要的内存灯光设置，并在每次登录 Windows 时重新应用。

开发它的原因是：开机后，[OpenRGB](https://openrgb.org) 有时显示内存灯已关闭，但灯其实还亮着。手动解决的办法是把亮度调高再调低，DIMMer 会自动替你完成。

## 功能

- 一个开关即可打开或关闭内存灯
- 可通过取色区、12 种预设颜色或十六进制代码选择任意颜色
- 亮度可在 1% 到 100% 之间调节，也支持鼠标滚轮
- 登录时以及从睡眠中恢复后，自动还原上次的设置
- 托盘图标会显示当前颜色

它只控制内存，不会改动 OpenRGB 中的其他设备。目前界面只有葡萄牙语。

## 系统要求

- Windows 10 或 11
- OpenRGB 正在运行，并在默认端口（6742）启用 SDK 服务器
- 内存能被 OpenRGB 识别，并具有支持亮度调节的 `Direct` 模式

已在 Kingston Fury DDR5、OpenRGB 1.1 和 Windows 11 上测试。其他内存也许可用，但尚未测试。

## 安装

1. 从[最新版本](https://github.com/ubyss/DIMMer/releases/latest)下载 `.zip` 文件并解压。
2. 在解压后的文件夹中打开终端并运行：

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

也可以直接运行 `dimmer.exe`，但这样不会随 Windows 启动。本程序没有数字签名，Windows 可能会显示警告。

### 从源代码编译

自行编译需要先安装 [Rust](https://rustup.rs)，以及带有 Windows SDK 的 Visual Studio C++ 生成工具。

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

脚本会把程序复制到 `%USERPROFILE%\dimmer`，并添加开机启动和开始菜单快捷方式。卸载时，先在面板中点击 **Sair**（退出），再删除该文件夹和两个 `DIMMer` 快捷方式。

## 工作原理

1. DIMMer 连接本机的 OpenRGB SDK 服务器（`127.0.0.1:6742`），不会建立任何其他连接。
2. 找到内存条，并选择它们的 `Direct` 模式。
3. 在登录时、从睡眠中恢复后以及关灯时，先发送一个略有不同的亮度，再发送最终亮度。这样即使 OpenRGB 认为没有变化，也会重新发送命令。
4. 从 OpenRGB 读回状态，确认更改已被接受；如果没有，则重试。

登录后，它最多等待 OpenRGB 3 分钟，随后再重复发送两次命令。开机时内存灯仍会短暂亮起，因为此时 Windows 还不能运行任何程序。

| 文件 | 作用 |
| --- | --- |
| `src/openrgb.rs` | OpenRGB SDK 客户端 |
| `src/painel.rs` | 面板布局、颜色逻辑、图标和测试 |
| `src/tela.rs` | 软件绘图 |
| `src/main.rs` | 窗口、托盘、输入和后台任务 |

设置保存在 `dimmer.cfg` 中，最近一次运行的日志保存在 `dimmer.log` 中，两者都与程序位于同一文件夹。

## 参与贡献

欢迎贡献，尤其是其他内存型号的测试结果和界面翻译。

1. 报告错误时，请新建 issue，并附上内存型号、OpenRGB 版本和 `dimmer.log` 的内容。
2. 如果改动较大，请先新建 issue 讨论。
3. Fork 本仓库并创建分支，每个 pull request 只处理一个主题。
4. 运行 `cargo test`，条件允许时请在真实硬件上测试，并在 pull request 中说明测试内容。

代码中的命名和注释使用葡萄牙语。issue 和 pull request 可以使用中文、英语或葡萄牙语。提交贡献即表示你同意以本项目的同一许可证发布你的贡献。

## 许可证：禁止商业使用

**不得出售 DIMMer，也不得将其用于商业用途。** 本项目采用 [PolyForm Noncommercial License 1.0.0](LICENSE.md)。

- **允许：** 出于非商业目的使用、学习、修改和分享，但须保留许可证和[版权声明](NOTICE)。
- **禁止：** 出售、将其纳入付费产品或服务，以及任何其他商业用途。

以上仅为摘要，一切以英文许可证原文为准。

DIMMer 是独立项目，与 OpenRGB 和 Kingston 没有关联。
