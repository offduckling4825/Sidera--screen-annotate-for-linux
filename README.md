<div align="center">

<img src="sidera.png" width="72" alt="星罗标志">

# Sidera · 星罗

**在课件上圈画，切到白板推演，翻回原页接着讲。**

[下载 3.3 RC1](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/tag/v3.3-Electro-rc.1) · [快速安装](#安装与开始使用) · [界面预览](#界面预览) · [文档目录](docs/README.md)

</div>

![星罗在勾股定理课件上批注，红笔写出 9 + 16 = 25，圈出斜边上的正方形面积](docs/assets/readme/3.3-rc1/lesson.png)

星罗是为 Linux 教室触控屏设计的开源批注工具。站在屏幕任意一侧，都能拿起画笔、翻页或打开白板。**不装 WPS 也能批注**，连接 WPS 演示后，还能从当前页放映、预览缩略图并按页找回笔迹。

## 安装与开始使用

下表列出星罗 [`3.3-Electro-rc.1` 候选版](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/tag/v3.3-Electro-rc.1)的安装包。也可查看[更新记录](CHANGELOG.md)或选择[其他版本](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases)。

| 系统 | x86-64 | ARM64 |
| --- | :---: | :---: |
| Debian / Ubuntu | [DEB](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera_3.3-Electro-rc.1_amd64.deb) | [DEB](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera_3.3-Electro-rc.1_arm64.deb) |
| Fedora | [RPM](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera-3.3-Electro.rc.1.x86_64.rpm) | [RPM](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera-3.3-Electro.rc.1.aarch64.rpm) |
| Arch Linux | [pkg.tar.zst](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera-3.3_electro_rc.1-1-x86_64.pkg.tar.zst) | [pkg.tar.zst](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera-3.3_electro_rc.1-1-aarch64.pkg.tar.zst) |
| [Windows 10 / 11](windows/README.md) | [ZIP](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/releases/download/v3.3-Electro-rc.1/sidera-windows-x64.zip) | — |

**Debian / Ubuntu** 用户可用 `dpkg --print-architecture` 确认架构。`amd64` 选 x86-64，`arm64` 选 ARM64。下载对应的 DEB，在文件所在目录运行以下命令，核对 SHA-256 后再安装。

```sh
arch=$(dpkg --print-architecture)
pkg="sidera_3.3-Electro-rc.1_${arch}.deb"
sha256sum "$pkg"
```

<details>
<summary>查看两个 RC1 安装包的 SHA-256 与系统依赖</summary>

```text
1bed59c0ee9f7d55dbd45407a0a30167e2e08b411512e6faef8acd6a19eb0bf3  sidera_3.3-Electro-rc.1_amd64.deb
1088c9629cfeb7354a5222179374e9351c33d422b00c651bd2c319bc0aa3cda7  sidera_3.3-Electro-rc.1_arm64.deb
```

以上两个 DEB 均声明依赖 `libc6 (>= 2.30)`、`libgcc-s1` 和 `python3`。其他构建请用 `dpkg-deb -f "$pkg" Architecture Depends` 检查。批量安装前请按[教室部署指南](README.classroom.md)试装。[旧版 U 盘工具](tools/usb-kit/README.md)面向特定的 ARM64 / X11 教室，不能直接装入此处的 RC1。

</details>

```sh
sudo apt install "./$pkg"
```

1. **打开星罗。** 首次连接 WPS 前，先保存文档并退出 WPS。使用 GNOME Wayland 时，请先看[桌面入口](#桌面与安装包兼容性)。其他桌面可直接从应用菜单启动 **Sidera**。
2. **试写一笔。** 点任一侧的画笔书写，再点光标就能操作下方的课件、网页或 PDF。
3. **连接 WPS（可选）。** 星罗会自动登记加载项。现在打开 WPS 演示，在「批注联动 → 连接状态」中检查连接。

## 界面预览

### 在课件上批注与翻页

| 放映前，选好画笔 | 放映中，预览目标页 |
| :---: | :---: |
| ![课件第 5 页，右侧展开十色画笔面板，选中红色 5 像素笔](docs/assets/readme/3.3-rc1/pen.png) | ![深色模式下从课件第 8 页预览第 6 页，右侧显示拨轮和缩略图](docs/assets/readme/3.3-rc1/page-preview.png) |

- **圈出重点。** 再点一次画笔可换颜色和笔宽。点「撤销」回退一步，点「清空」后还能用「恢复」找回本页笔迹。
- **回看例题。** WPS 联动且支持跳页时，点页码，拨动或输入目标页码。放映中可点缩略图或「跳转」确认。页内动画不会切走当前批注。
- **保留批注。** 同一次放映中可翻回原页查看笔迹。开始或结束联动放映时，星罗会清空课件批注。需要留存的内容请提前截图。
- **给课件让位。** 按住工具栏顶部或底部拖动，点顶部箭头可收起。点任一侧的画笔或页码，面板就会在这一侧打开。

### 切到白板，展开推导

| 白板 · 编辑椭圆 | 绿板 · 手写推导 |
| :---: | :---: |
| ![白板上的椭圆、焦点和旋转柄，底栏可调格距、轴比与大小](docs/assets/readme/3.3-rc1/ellipse.png) | ![绿板上用白笔和黄笔画出直角三角形，逐步验算勾股定理](docs/assets/readme/3.3-rc1/green-board.png) |

白板有 **10 页**，独立于课件。每页可以放一个坐标系、椭圆、双曲线或抛物线。拖动中心移动图形，拖圆柄旋转，点参数值可直接输入。需要给下一步腾地方时，用「框选」移走一组笔迹。

> [!IMPORTANT]
> **退出白板前，先截图保存要留下的板书。** 切回课件会清除本次白板的笔迹和图形，并恢复课件上的批注。退出星罗后，批注也不会自动保存。

### 调整工具栏与阅读方式

| 浅色 · 外观设置 | 深色 · 实验性功能 |
| :---: | :---: |
| ![外观设置显示主题色、工具栏不透明度、大小和垂直位置](docs/assets/readme/3.3-rc1/appearance.png) | ![深色设置中的长页面连续滚动与页面预览缓存，两个开关均关闭](docs/assets/readme/3.3-rc1/experiments.png) |

在托盘打开「设置 → 外观」，可选择浅色、深色或跟随系统，白板底色和笔迹颜色保持不变。工具栏大小可调至 50%–140%。

阅读长文档时，可在「实验性功能」开启「长页面连续滚动」，拖动侧栏滚轮调速，松手即停。

RC1 授课时建议**保持「页面预览缓存」关闭**。开启后可预取相邻页缩略图，但连续翻页再返回时，[部分旧页笔迹可能丢失](docs/ISSUES.md#s05--页缓存静默丢失与容量差异)。默认关闭此项也能使用选页预览。

*以上 7 张图由 RC1 的 Rust 界面绘制代码离线生成，使用示例课件、笔迹与模拟的 WPS 联动状态。[查看旧版截图](docs/assets/screenshots/README.md)*

## 桌面与安装包兼容性

| 使用环境 | 如何启动 | 注意事项 |
| --- | --- | --- |
| X11 | 打开 **Sidera** | 需要桌面合成器支持透明显示。触摸优先使用 XInput 2.2。 |
| GNOME Wayland | 以普通用户运行 `sidera-gnome-install`，保存工作并注销重登，再选 **Sidera（GNOME 原生）** | [扩展](compat/gnome-extension/README.md)声明支持 GNOME 46–50，各版本实测范围见[测试记录](docs/TEST_ENVIRONMENT.md)。 |
| 支持 layer-shell 的 Wayland 桌面 | 打开 **Sidera** | 翻页、截图和剪贴板能力取决于合成器与可用协议。 |
| 需要 XWayland 的桌面 | 退出已运行的星罗，选 **Sidera（兼容模式）** | 部分 Mutter / XWayland 组合存在[兼容性限制](docs/audit/COMPATIBILITY_2026-10-24.md)。 |

<details>
<summary>没有课件页码、触摸不灵或无法启动时怎么排查？</summary>

- **没有页码。** 保存文档并退出 WPS，在「设置 → 加载项」中重新登记加载项，或用普通用户执行 `sidera-wps-addin-install`。重新打开 WPS 演示，核对[按钮与页码状态](wps-addin/README.md#按钮与页码状态)。未连接时仍可书写，翻页取决于桌面的按键模拟能力。
- **手掌擦除没有触发。** 检查设备是否上报触点面积。X11 缺少触摸类时可回退到 evdev，需有设备读取权限。详见[教室部署指南](README.classroom.md)。
- **启动失败。** 查看 `${XDG_STATE_HOME:-$HOME/.local/state}/sidera/startup-error.log`。能打开设置时，可从「关于」查看「系统诊断」和「运行日志」。反馈前请移除个人路径和课件信息。

</details>

## 从源码构建

Linux 主版本使用 Rust 1.93.1 和 tiny-skia，无需 Qt。在仓库根目录执行以下命令，生成的程序位于 `rust/target/release/sidera`。

```sh
cd rust
cargo build --release --locked
cargo test --locked
```

<details>
<summary>Linux 打包、C++ 旧版与 Windows 构建</summary>

- **Linux 打包。** 在 `rust/` 下按目标架构运行 [build_amd64.sh](rust/build_amd64.sh) 或 [build_aarch64.sh](rust/build_aarch64.sh)，产物位于 `rust/dist/`。容器构建需自行准备 sysroot。ARM64 交叉编译还需 `rustup target add --toolchain 1.93.1 aarch64-unknown-linux-gnu`。详见[构建脚本](rust/build_container.sh)和 [Arch 配方](rust/arch/PKGBUILD)。
- **C++ / Qt5 旧版。** 安装 Qt5、X11、XCB、Xext 和 Xtst 开发包后，在仓库根目录执行 `make -C cpp -j"$(nproc)"`。两版共用 [WPS 加载项](wps-addin/README.md)和 `sidera` 包名，安装时会互相替换。
- **Windows x64。** 共享 Rust 核心，覆盖层、触摸和打包使用 Windows 实现。构建步骤与验证范围见 [Windows 工作区](windows/README.md)。

</details>

## 参与项目

欢迎在 [Sidera Issues](https://github.com/offduckling4825/Sidera--screen-annotate-for-linux/issues) 反馈问题或分享课堂使用建议。报告故障时请附上[复现信息](CONTRIBUTING.md#有用的问题反馈)。安全问题请按[安全政策](SECURITY.md)私密报告。提交代码或文档时，请从 `main` 创建短分支，按[协作约定](AGENTS.md)向 `main` 提交 PR。

[文档目录](docs/README.md) · [贡献指南](CONTRIBUTING.md) · [项目结构](docs/PROJECT_ANALYSIS.md) · [测试环境](docs/TEST_ENVIRONMENT.md) · [问题清单](docs/ISSUES.md) · [重构计划](docs/REFACTOR_PLAN.md)

项目作者 **Carl_Jin**，贡献者 **Gary_6Stones**、**ofkuyu**。项目沿用 [GNU GPL v3](LICENSE) · [第三方许可](LICENSES.md) · [作者与致谢](NOTICE.md) · [开发计划](TODO.md)
