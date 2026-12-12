<div align="center">

![Sidera 标志](sidera.png)

# Sidera · 星罗

**Linux 课堂批注 · 白板书写 · WPS 演示联动**

轻量、免费、开源：把注意力留给课堂。

[![CI](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/actions/workflows/ci.yml)
[![阶段](https://img.shields.io/badge/3.3-Electro-stable-b98237?style=flat-square)](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux)
[![平台](https://img.shields.io/badge/platform-Linux-5a6f69?style=flat-square)](#桌面与安装包兼容性)
[![许可](https://img.shields.io/badge/license-GPL_v3-5a6f69?style=flat-square)](LICENSE)

[界面预览](#界面预览) · [安装与开始使用](#安装与开始使用) · [从源码构建](#从源码构建) · [更新记录](CHANGELOG.md) · [参与贡献](CONTRIBUTING.md) · [安全政策](SECURITY.md) · [许可证](LICENSES.md)

</div>

> **Sidera（星罗）** 原作者为 **Carl_Jin（jinyicheng）**；本仓库 `offduckling4825/Sidera--screen-annotate-for-linux` 是上游主仓库。
>
> 贡献者 **shizhelei、Gary_6Stones** 在个人 fork 的 [`custom` 分支](https://github.com/shi-zhe-lei/Sidera--screen-annotate-for-linux/tree/custom) 上完成了课堂体验与兼容性改进，包括浅色/深色主题、GNOME 扩展、原生 Wayland、USB 离线部署套件、测试与文档等。相关改动已合并到本仓库 `main` 分支；第三方 fork 构建的版本不属于上游官方发行版，原作者版权与署名保持不变。

## 两套实现

本仓库提供 Rust 版和 C++ / Qt5 版两套实现。它们共用同一份 WPS 加载项（`wps-addin/`）和本地 HTTP 桥协议（`127.0.0.1:16666`），可以按机器和课堂环境选择其中一套安装。

| 版本 | 技术栈 | 版本号 | 适用场景 |
| --- | --- | --- | --- |
| **Rust 版（主推）** | 纯 Rust，不依赖 Qt / libX11；tiny-skia 光栅化，可选 wgpu 合成 | `3.3-Electro-stable` | X11 与 Wayland 通用；轻量、低依赖，适合老机器和国产化教室机 |
| **C++ / Qt5 版（legacy）** | C++17 + Qt5 | `3.3-Electro-rc.1` | 经典实现，长期在 X11 教室环境验证 |

> Rust 版主程序不硬链接 Qt、libX11 或 Vulkan；基础运行依赖为 `libc6` 与 `libgcc-s1`，Wayland、GPU 等能力按桌面环境动态加载。两套实现使用相同的 `sidera` 包名，安装会替换已有版本，**二选一安装**。

## 界面预览

![PPT 放映前：课件画面上显示 Sidera 左右工具栏和批注入口](https://github.com/user-attachments/assets/777ce3fc-e76c-4650-86ba-12a4c1845ea6)

*PPT 放映前：工具栏和批注入口已就绪，可直接在课件上书写。*

| PPT 放映中 | 设置界面 |
| :---: | :---: |
| ![PPT 放映中界面](https://github.com/user-attachments/assets/23399457-4d09-4afd-b9a3-729bf51b78a0) | ![Sidera 设置界面](https://github.com/user-attachments/assets/b6ab9f3c-f849-404d-a841-e8c2cf8b5c58) |
| 放映时只保留批注和翻页入口。 | 可调整主题、工具栏、触摸、WPS 联动、进程屏蔽和诊断。 |

| 白色白板 | 绿色白板 |
| :---: | :---: |
| ![白色背景白板](https://github.com/user-attachments/assets/17a05914-889d-45b5-87c9-c69d9774a3b3) | ![绿色背景白板](https://github.com/user-attachments/assets/8b295bf4-694a-4c36-b5d4-5155b4915447) |
| 白色背景，适合明亮教室。 | 墨绿背景，适合传统板书。 |

![页码拨轮与跳页按钮](https://github.com/user-attachments/assets/00dcb002-66d5-4af8-962d-00e2498fe1dc)

*页码跳转：先选择页码，再确认跳转，减少误触。*

## 核心特性

- **屏幕批注**：自由画笔、20/30/60/80 四档橡皮、10 色色盘，支持多指同时绘画；笔迹会随落笔时间由细变粗。
- **点击穿透**：光标模式下，只有工具栏和弹窗接收输入，其余透明区域直接交给桌面和课件。
- **白板模式**：一键把透明批注层变为不透明白板，背景可在墨绿与白色之间切换；白板内容和外部放映相互隔离。
- **手掌/大触点橡皮**：手背、大面积触点或多指接触会临时切换为大号橡皮，单点接触恢复画笔；阈值和倍率可调。
- **撤回与恢复**：撤回最多保留 12 步；手动清空后，还能用“恢复”找回刚才的整页笔迹。
- **截图**：抓取屏幕并保存为 PNG，复制到剪贴板（取决于桌面后端能力）。
- **托盘与进程屏蔽**：托盘可打开设置、切换批注/光标、进入白板和退出；设置中可以扫描并屏蔽启动后不需要的进程。
- **WPS 演示联动**：提供页码、跳页、从当前页开始、上下翻页和放映状态；命令优先走 WebSocket，不可用时回退 SSE。只有真实换页才切换批注缓存，页内动画不会丢失笔迹。
- **双架构**：原生支持 x86_64（amd64）和 aarch64（arm64），适配国产化 Linux 教室机。
- **页面缓存**：默认在当前页前后保留 1–5 页原图，并预取相邻页缩略图；可在“设置 → 常规”调整页数。
- **可选 GPU 渲染**：Linux 启动时优先尝试 OpenGL，再尝试 Vulkan；Windows 使用 D3D12 + DirectComposition 透明合成。白板背景、网格和圆锥曲线由 wgpu 绘制，探测或 surface 创建失败时自动回退 tiny-skia CPU。“渲染兼容模式”默认关闭，关闭时优先 GPU，开启后强制 CPU（重启生效）。

## 课堂操作

### 批注与工具

- 默认显示光标和画笔。点画笔会展开橡皮、清空和撤销；再次点画笔或橡皮可调整笔尖、橡皮参数。
- 光标模式下，连点侧栏的上下箭头可以连续翻页。页面和笔迹立即切换，翻页键留在原位。停止点按后，有笔迹的页面等 600 毫秒展开画笔组，空白页等 900 毫秒收起。用键盘、翻页笔或 WPS 自身翻页时，画笔组立即跟随页面变化。
- 清空当前页后会先回到光标；此时只额外保留本页的“恢复”入口。
- 工具栏可以按住上下两端拖动；收起后，屏幕两侧的细长按钮仍可拖动。点一下立即展开，边缘细线表示距离自动展开还剩多久。
- 笔尖颜色跟随当前色盘，橡皮图标随尺寸变化；按下反馈比悬停反馈更明显，方便触屏操作。

### 白板

- 点「白板」就能书写，点「背景色」可切换白板和绿板。每页可以放一个坐标系或一条圆锥曲线。翻页时随页保存，清空只清除笔迹。
- 白板背景可在墨绿和白色之间切换。退出白板会清空本次白板内容并返回普通批注页；**退出程序后不持久保存笔迹和图形**。
- 从底栏选择图形和方向。拖动中心可移动图形，拖动圆柄可旋转；参数既能拖动，也能点数值直接输入。
- 点“完成”可以继续书写；再次点同一图形可继续编辑。点“归位”恢复居中和正向，侧栏“撤回”可撤销图形改动。
- 点“框选”后拖出矩形，再拖动选中的笔迹。点“完成”或框外空白处放下，点“取消”恢复原位；框内没有笔迹时可以立即重选。

### 翻页、页码与 WPS

- 联动在线时显示当前页、总页数和放映状态，并支持 API 上下翻页、绿色“从当前页开始”和结束放映。
- 真实换页会切换批注页缓存；页内动画只更新画面，不会切换页缓存。
- 点任一侧的页码，拨动或输入数字即可预览板书。按住缩略图时会出现主题色边框，松手跳转，移到图外再松手就取消。WPS 放映时也能这样操作。
- 未连接 WPS 时，默认用桌面模拟上下键和 Esc，页码区域自动隐藏；翻页不需要申请共享桌面权限。

### 启动与外观

- 支持浅色、深色或跟随系统主题，课堂配色和触摸反馈保持不变。
- 启动页显示当前准备状态，两侧工具栏从中间向上下展开。
- 工具栏大小可在 50%–140% 之间以 1% 步长调节。
- 设置分为常规、外观、加载项、实验性功能和关于；诊断信息与运行日志可直接在设置中查看。
- “渲染兼容模式”默认关闭：关闭时优先 GPU，开启后仅使用 CPU。若驱动同时支持 OpenGL 和 Vulkan，还会显示渲染后端切换；默认自动并优先 OpenGL。

放映按钮、页码和翻页不可用时的具体表现，见 [WPS 按钮与页码状态](wps-addin/README.md#按钮与页码状态)。

## 桌面与安装包兼容性

**桌面后端支持与 DEB 能否安装是两个问题。** 除了桌面环境，还需要匹配处理器架构和系统库版本。

| 桌面环境 | 实现路径 | 使用边界 |
| --- | --- | --- |
| X11 | 原生 X11 覆盖层与点击穿透 | 不要求 Wayland；触摸取决于设备和 XInput。 |
| GNOME Wayland | 配套 GNOME Shell 原生扩展 | 需要按用户安装扩展；元数据列出 GNOME 46–50，不代表这些版本都已逐一实测。 |
| GNOME 兼容入口 | XWayland | 保留兼容路径；特定 Mutter / Xwayland 组合存在系统侧限制，见[兼容性记录](docs/audit/COMPATIBILITY_2026-10-24.md)。 |
| 支持 layer-shell 的 Wayland 桌面 | 原生 Wayland | 输入模拟、截图和剪贴板按合成器协议能力工作；缺少协议时对应功能可能不可用。 |
| amd64 / ARM64 | 提供两种原生架构的 DEB | 实际依赖以 DEB 的 `Depends` 和对应 BUILDINFO 为准，真实桌面仍需验收。 |
| 麒麟等发行版 | 需要匹配系统库与桌面环境 | 分别核对架构、glibc 和桌面版本，不能只看处理器名称。 |

GPU 渲染用于 Linux X11 / Wayland 主覆盖层和 Windows 覆盖层（D3D12 + DirectComposition）；GNOME 原生扩展仍由 CPU 合成。GPU 驱动或合成器不支持透明 surface 时，Windows 与 Linux 都会自动回退到 tiny-skia CPU。

### 触摸（X11）

- 优先使用 **XInput 2.2 触摸**。驱动或服务器暴露触摸类后，程序会在启动时协商 `XIQueryVersion(2,2)`。
- 服务器不暴露触摸类时，回退到**直接读取内核 evdev**：支持 MT 协议 A/B、接触面积，并自动排除触摸板。
- evdev 需要读取 `/dev/input`；DEB/Arch 包会安装 `uaccess` udev 规则，源码运行时可用设置里的“加入 input 组”授权。
- 手背橡皮依赖设备上报尺寸轴；读不到接触面积时，按多指路径处理。

## 安装与开始使用

### 1. 安装 DEB

从 Releases 下载对应架构的 DEB 和 `SHA256SUMS`，先核对架构与 glibc：

```sh
dpkg --print-architecture
getconf GNU_LIBC_VERSION
```

Rust 版当前为 `3.3-Electro-stable`；C++ / Qt5 版（legacy）仍为 `3.3-Electro-rc.1`。两者使用相同的 `sidera` 包名，**二选一安装**：

```sh
sudo apt install ./sidera_3.3-Electro-stable_amd64.deb   # amd64
sudo apt install ./sidera_3.3-Electro-stable_arm64.deb   # arm64
```

> 也可以直接用 `dpkg -i`，但推荐 `apt install ./xxx.deb`，让包管理器补齐依赖。不要跳过依赖检查，也不要替换系统 libc。

RPM / Arch 包可由源码构建（见下文），文件名分别为 `sidera-3.3-Electro.stable.<arch>.rpm`（RPM 使用 `Version: 3.3` + `Release: Electro.stable`）和 `sidera-3.3_electro_stable-1-<arch>.pkg.tar.zst`（Arch 的 `pkgver` 不允许 `-`，改用 `_`）。

### 2. 选择桌面入口

- **普通 Sidera**：自动选择可用后端。
- **Sidera（GNOME 原生）**：使用配套 GNOME 扩展。安装后以普通用户执行 `sidera-gnome-install`；首次安装或更新已加载扩展后，保存工作并注销、重新登录。
- **Sidera（兼容模式）**：使用 X11 / XWayland。

`sidera-gnome-install` 使用 Python 3；DEB 将 `python3` 列为推荐依赖，未安装时主程序仍可运行，但无法使用 GNOME 原生扩展安装器。

切换入口前先退出已有 Sidera。更多说明见 [GNOME 扩展](compat/gnome-extension/README.md)；独立的 [Wayland 测试桌面](compat/wayland-lab/README.md) 可用于隔离验证。

### 3. 连接 WPS 演示

先关闭 WPS，再以普通用户执行：

```sh
sidera-wps-addin-install
```

然后**先打开 Sidera**（Rust 版默认开启 WPS 联动；C++ 版需要在设置中开启“WPS 联动”），再打开 WPS 演示。首次登记或更新加载项后，需要重新打开 WPS。功能是否可用取决于 WPS 版本提供的加载项 API。详见 [WPS 加载项说明](wps-addin/README.md) 和 [教室部署指南](README.classroom.md)。

启动失败时查看 `${XDG_STATE_HOME:-$HOME/.local/state}/sidera/startup-error.log`。课堂诊断日志写入 `~/sidera-diagnostic.log`，也可以在“设置 → 诊断信息 / 日志”中查看带 `[INFO]`、`[WARN]`、`[ERROR]` 级别的最近记录。提交日志前请移除用户名、课件路径和个人信息。

现场排查渲染问题时，可用 `SIDERA_PERF=1` 输出 UI 渲染、ink/UI 上传、交换链获取和 present 的分段耗时；`SIDERA_RENDER=cpu|gl|vulkan|dx12` 可临时强制渲染路径（Windows 使用 `dx12`）。

## 从源码构建

### Rust 版

工具链固定为 **1.93.1**（见 `rust/rust-toolchain.toml`）。构建产物不硬链接 Qt、libX11 或 Vulkan；基础运行依赖是 `libc6` 和 `libgcc-s1`。GPU 渲染按需动态加载 Vulkan / EGL；Windows 通过 D3D12 + DirectComposition 呈现，驱动不可用或探测失败时自动回退到 tiny-skia CPU。

```sh
cd rust
cargo build --release --locked     # 产物: rust/target/release/sidera
cargo test --locked
```

**容器编译 + 主机打包（推荐用于发布）**：amd64 在 `amd64-sysroot` 容器里原生编译；aarch64 在同一 amd64 容器里用 x86_64 rustc 交叉编译，链接器和目标库来自工具链 `ld.lld` 与 `aarch64-sysroot`，不再用 QEMU 慢速运行 aarch64 rustc。两种架构共用同一套打包流程：

```sh
cd rust
./build_amd64.sh        # 容器编译 + 打包 deb/rpm/arch（amd64）
./build_aarch64.sh      # amd64 容器交叉编译 + 打包（aarch64）
./build_amd64.sh --no-pkg   # 只编译，不打包
```

- aarch64 交叉编译首次需要对应工具链的标准库：`rustup target add --toolchain 1.93.1 aarch64-unknown-linux-gnu`；不需要 `qemu-aarch64-static` 或 aarch64 宿主工具链。
- 打包工具：`dpkg-deb`（deb）、`rpmbuild`（rpm，支持 `--target aarch64`）、`bsdtar` + `zstd` + `fakeroot`（Arch）。
- 底层脚本：`build_container.sh <arch>` 负责编译，`build_deb.sh`、`build_rpm.sh`、`build_arch.sh <arch>` 负责打包。
- sysroot **不在仓库中**（体积大、已 gitignore），需要自行准备。`build_container.sh` 优先使用项目内 `.toolchains/rustup`，否则使用 `~/.rustup` 的 1.93.1 工具链；可用 `SIDERA_RUST_TOOLCHAIN` 覆盖。
- 打包产物统一放在 `rust/dist/`：Rust 版为 `sidera_<版本>_<架构>.deb`，另有 `sidera-<版本>.<架构>.rpm` 和 `sidera-<版本>-1-<架构>.pkg.tar.zst`。
- Arch 源码包配方见 `rust/arch/PKGBUILD`（供 AUR 用户 `makepkg`）。

### C++ / Qt5 版

```sh
# Ubuntu / Debian / Deepin / UOS
sudo apt install -y build-essential pkg-config \
  qtbase5-dev libqt5widgets5 libqt5network5 \
  libx11-dev libxcb1-dev libxext-dev libxtst-dev

cd cpp
make -j$(nproc)            # 本机编译 → cpp/annotate_amd64
./annotate_amd64
```

也可以使用仓库内的容器脚本：`cpp/build_amd64.sh` / `cpp/build_aarch64.sh`（容器编译 + 打 DEB）。C++ 版与 Rust 版使用相同的 `sidera` 包名，文件名加 `-cpp` 区分，产物在 `rust/dist/sidera-cpp_<版本>_<架构>.deb`。

## 项目结构

```
.
├── rust/         # Rust 版（主推）：Cargo 工程、构建/打包脚本、UI/主题/Wayland/GPU 模块
├── cpp/          # C++ / Qt5 版（legacy）：Makefile、src/、打包脚本
├── windows/      # Windows 10 x64 移植工作区（实验性，复用 rust/ 核心）
├── protocols/    # Wayland 协议 XML（两版共用）
├── wps-addin/    # WPS JS 加载项（两版共用）
├── compat/       # GNOME 扩展、独立 Wayland 测试桌面、特定环境修补
├── tools/        # 测试/发布辅助（隔离运行、DEB 依赖、USB 离线套件等）
├── docs/         # 预览、审计、测试与设计文档
└── README.md / LICENSE / LICENSES.md / NOTICE.md
```

Rust 源码要点（`rust/src/`）：`main.rs`（入口、事件与触摸路由）、`app.rs`（状态、配置、分页缓存）、`ui.rs` 与 `ui_theme.rs` / `ui_icons.rs`（手绘 UI 与主题）、`paint.rs`（tiny-skia 笔迹）、`gesture.rs`（手背/多指状态机）、`gpu.rs`（wgpu 探测、合成与白板 shader）、`x11.rs`（覆盖层、XShape、XTest、触摸）、`wayland*.rs`（layer-shell 与原生 Wayland）、`wps.rs`（本地 HTTP/WebSocket 桥）、`touch_evdev.rs`（evdev 触摸）、`uinput.rs`（内核虚拟键盘）等。

## 路线规划与 Wayland 适配

- **Rust 版原生支持 Wayland**：通过 `wlr-layer-shell`（niri、sway、hyprland 等）实现 Overlay 层置顶和 `wl_surface` 输入区域；没有 `zwp_virtual_keyboard` 的合成器回退到 `uinput`。
- **X11 兼容**：`x11rb` 直连，使用 ARGB 覆盖层、XShape 穿透和 XTest 注入，不依赖 `libX11` / `libXtst`。
- **触摸**：优先 XInput 2.2；没有触摸类时使用 evdev。
- **截图**：X11 直接抓屏；Wayland 没有 `wlr-screencopy` 时走 `xdg-desktop-portal`。
- **WPS 联动**：加载项 WebSocket 双向通信已完成，SSE 保留为回退通道。
- **渲染**：tiny-skia CPU 光栅化作为保底；wgpu 负责可选的合成与白板图形。Windows 端的 DX12 / DirectComposition 路径留待后续评估。
- **全局快捷键**：计划迁移到现代 Linux 的 `org.freedesktop.portal.GlobalShortcuts` 协议。

## 项目导航

| 栏目 | 内容 |
| --- | --- |
| [更新记录](CHANGELOG.md) | 面向使用者的版本变化与已知限制 |
| [贡献指南](CONTRIBUTING.md) | 分支约定、构建、反馈与提交方式 |
| [安全政策](SECURITY.md) | 私密漏洞报告、权限范围与维护边界 |
| [许可证说明](LICENSES.md) · [GPL 原文](LICENSE) | 上游授权与第三方许可的关系 |
| [作者与致谢](NOTICE.md) | 原作者与本分支贡献归属 |
| [项目分析](docs/PROJECT_ANALYSIS.md) · [问题清单](docs/ISSUES.md) | 架构评审与尚待解决的问题 |
| [重构计划](docs/REFACTOR_PLAN.md) · [测试环境](docs/TEST_ENVIRONMENT.md) | 后续改进顺序与验证记录 |
| [功能待办](TODO.md) | 应用避让、常驻音频按钮与播放/静音提示等后续功能 |

## 贡献 · 许可证 · 安全

开发流程见 [AGENTS.md](AGENTS.md)：`main` 是唯一长期分支，所有改动从短分支发起 PR，CI 全绿后 squash 合并。PR 描述按[模板](.github/pull_request_template.md)写清动机、改动和验证范围。

- Rust 版提交前至少运行 `cd rust && cargo test --locked`。
- 涉及运行时、界面或打包时，用仓库脚本构建 amd64 和 aarch64，并核对安装后的版本。
- 界面改动附渲染预览；保持轻量、无冗余依赖的设计理念。

欢迎通过 [Issue](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/issues) 反馈可复现的问题。安全问题请使用私密漏洞报告，不要在公开 Issue 中附带敏感信息。

**本项目沿用 GNU GPL v3，并非 MIT 项目。** 原作者版权与许可原文保留在 [LICENSE](LICENSE)；第三方组件若采用 MIT 等许可，仍遵循各自声明，详见 [许可证说明](LICENSES.md)。感谢上游 Sidera、早期定制分支的贡献者以及所有依赖项目。
