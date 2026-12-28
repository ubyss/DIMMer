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

DIMMer 通过 [PawnIO](https://pawnio.eu) 驱动直接与内存通信，不需要 OpenRGB 或其他灯光软件。

## 功能

- 一个开关即可打开或关闭内存灯
- 可通过取色区、12 种预设颜色或十六进制代码选择任意颜色
- 亮度可在 1% 到 100% 之间调节，也支持鼠标滚轮
- 登录时以及从睡眠中恢复后，自动还原上次的设置
- 托盘图标会显示当前颜色

它只控制内存。目前界面只有葡萄牙语。

## 系统要求

- Windows 10 或 11
- 使用标准芯片组 SMBus 的 AMD 主板（已在 X870 上测试）
- 已安装 [PawnIO](https://pawnio.eu) 驱动
- Kingston Fury DDR5 RGB 内存，且没有混用其他品牌

已在 Kingston Fury DDR5（KF552C40-32）、ASRock X870 Pro-A WiFi 和 Windows 11 上测试。0.3 及更早版本通过 OpenRGB 工作，支持 OpenRGB 所支持的内存。

## 安装

1. 从[最新版本](https://github.com/ubyss/DIMMer/releases/latest)下载 `.zip` 文件并解压。
2. 在解压后的文件夹中打开终端并运行：

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

Windows 会请求管理员权限，因为 PawnIO 只接受管理员访问。程序没有数字签名，Windows 可能会显示警告。

### 从源代码编译

自行编译需要 [Rust](https://rustup.rs) 以及带有 Windows SDK 的 Visual Studio C++ 生成工具。还需要把 [PawnIO 模块](https://github.com/namazso/PawnIO.Modules/releases)中的 `SmbusPIIX4.bin` 复制到 `install.ps1` 旁边。

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

脚本会把程序复制到 `C:\Program Files\DIMMer`，添加开始菜单快捷方式，并在任务计划程序中创建登录时启动的 `DIMMer` 任务。卸载时，在面板中点击 **Sair**（退出），然后删除该文件夹、任务和快捷方式。

## 工作原理

1. DIMMer 通过 SMBIOS 表确认所有内存都是 Kingston DDR5。它不会建立任何网络连接。
2. 将已签名的 `SmbusPIIX4.bin` 模块加载到 PawnIO，并在 SMBus 上查找每条内存的 Fury 灯光控制器。
3. 发送颜色和亮度。在登录时、从睡眠中恢复后以及每次确定选择时，都会重新发送全部内容，不假设内存当前的状态。
4. 从内存读回模式和亮度，确认更改已被接受；如果没有，则重试。

登录后，它最多重试 3 分钟，随后再重复发送两次命令。开机时内存灯仍会短暂亮起，因为此时 Windows 还不能运行任何程序。

| 文件 | 作用 |
| --- | --- |
| `src/ram.rs` | Kingston Fury DDR5 灯光协议和测试 |
| `src/pawnio.rs` | 通过 PawnIO 访问 SMBus |
| `src/painel.rs` | 面板布局、颜色逻辑、图标和测试 |
| `src/tela.rs` | 软件绘图 |
| `src/main.rs` | 窗口、托盘、输入和后台任务 |

设置保存在 `dimmer.cfg` 中，最近一次运行的日志保存在 `dimmer.log` 中，两者都与程序位于同一文件夹。

## 参与贡献

欢迎贡献，尤其是其他内存型号的测试结果和界面翻译。

1. 报告错误时，请新建 issue，并附上内存和主板型号以及 `dimmer.log` 的内容。
2. 如果改动较大，请先新建 issue 讨论。
3. Fork 本仓库并创建分支，每个 pull request 只处理一个主题。
4. 运行 `cargo test`，条件允许时请在真实硬件上测试，并在 pull request 中说明测试内容。

代码中的命名和注释使用葡萄牙语。issue 和 pull request 可以使用中文、英语或葡萄牙语。提交贡献即表示你同意以本项目的同一许可证发布你的贡献。

## 许可证：禁止商业使用

**不得出售 DIMMer，也不得将其用于商业用途。** 本项目采用 [PolyForm Noncommercial License 1.0.0](LICENSE.md)。

- **允许：** 出于非商业目的使用、学习、修改和分享，但须保留许可证和[版权声明](NOTICE)。
- **禁止：** 出售、将其纳入付费产品或服务，以及任何其他商业用途。

以上仅为摘要，一切以英文许可证原文为准。

DIMMer 是独立项目，与 Kingston、PawnIO 和 OpenRGB 没有关联。
