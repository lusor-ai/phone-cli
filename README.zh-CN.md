# phone-cli

让你的 AI Agent 控制任意一台手机。

![phone-cli: 在终端控制真实 iPhone 或 Android 手机](.github/assets/phone-cli-hero.jpg)

<p align="center">
  <a href="https://github.com/lusor-ai/phone-cli/actions/workflows/ci.yml"><img src="https://github.com/lusor-ai/phone-cli/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://www.npmjs.com/package/phone-cli"><img src="https://badgen.net/npm/v/phone-cli" alt="npm version"></a>
  <a href="LICENSE"><img src="https://badgen.net/badge/license/MIT/blue" alt="MIT License"></a>
  <a href="https://glama.ai/mcp/servers/lusor-ai/phone-cli"><img src="https://glama.ai/mcp/servers/lusor-ai/phone-cli/badges/score.svg" alt="Glama MCP score"></a>
</p>

<p align="center">
  <a href="https://x.com/lusor_ai"><img src="https://shieldcn.dev/badge/Follow_on_X-000000.svg?size=sm&logoColor=fff&logo=x" alt="Follow on X"></a>
  <a href="https://discord.gg/9tET4gQPV4"><img src="https://shieldcn.dev/badge/Join_the_Discord-5865F2.svg?size=sm&logoColor=fff&logo=discord" alt="Join the Discord"></a>
  <a href="https://lusor.ai"><img src="https://shieldcn.dev/badge/Visit_lusor.ai-111111.svg?size=sm&logoColor=fff" alt="Visit lusor.ai"></a>
</p>

<p align="center">
  <a href="#快速开始">快速开始</a> · <a href="#平台支持">平台支持</a> · <a href="#一句提示完成配置">一句提示配置</a> · <a href="#mcp-服务器">MCP (一键安装)</a> · <a href="#命令参考">命令参考</a>
</p>

<!-- Keep these links. Translations will automatically update with the README. -->
[Deutsch](https://zdoc.app/de/lusor-ai/phone-cli) | 
[English](README.md) | 
[Español](https://zdoc.app/es/lusor-ai/phone-cli) | 
[Français](https://zdoc.app/fr/lusor-ai/phone-cli) | 
[日本語](https://zdoc.app/ja/lusor-ai/phone-cli) | 
[한국어](README.ko.md) | 
[Português](https://zdoc.app/pt/lusor-ai/phone-cli) | 
[Русский](https://zdoc.app/ru/lusor-ai/phone-cli) | 
**简体中文**

`phone-cli` 为编程 Agent 提供统一的命令行工具和 MCP 服务器（stdio 与本地回环 Streamable HTTP），可控制真实 iPhone、Android 手机、模拟器、仿真器，以及可选的云手机。本地模式直接在本机运行：不需要 Lusor 账号，不需要模型 API Key，也不采集任何遥测数据。

## 快速开始

```bash
npm install -g phone-cli
phone devices
phone doctor
phone snapshot
```

也可以不全局安装，直接运行 `npx -y phone-cli devices`。全局安装会同时提供 `phone` 和 `phone-cli` 两个命令。

**高频调用建议。** 每次执行 `npx phone-cli` 都要多花约 3.5 秒做包解析，容易错过 2 到 3 秒内自动隐藏的视频播放控件这类浮层。建议用 `npm install -g phone-cli` 全局安装（二进制启动约 12 ms），再配合 `phone daemon start` 和 `--daemon`（或 `PHONE_CLI_DAEMON=1`）让设备会话保持热态，快照约 500 ms。

预编译的 npm 与 GitHub Release 二进制包覆盖 macOS（`arm64`、`x64`）、Linux（`x64`）和 Windows（`x64`）。Linux（`arm64`）需要用 Rust 从源码编译（`git clone https://github.com/lusor-ai/phone-cli && cd phone-cli/crates && cargo build --release -p phone-cli`）。

## v0.7.11 包含的特性

[github.com/lusor-ai/phone-cli](https://github.com/lusor-ai/phone-cli) 上的 `phone-cli` `v0.7.11` 包含全部 28 个扁平 CLI 命令、`--format <compact|markdown|json>`（别名 `md`）、全部 4 个内置技能文件，以及全部 16 个 MCP 工具名（通过 stdio 或本地回环 Streamable HTTP 提供）：

- **专用的 `phone no-thanks` 命令（`v0.7.1`）。** 可从选定的本地 iPhone 或 Android 设备卸载 Claude（`com.anthropic.claude`）：Android 走系统设置的应用信息页，iOS 走主屏幕长按，支持跨 25 种以上语言的多页查找，并带有严格的身份校验与安全拒止；卸载后会验证是否已移除。传入 `--direct`（`--confirm`）可直接执行系统级卸载。

- **常驻本地守护进程与 Android Helper DEX（`v0.7.0`）。** `phone daemon start|stop|status` 通过仅限属主访问的 Unix 套接字（`$XDG_RUNTIME_DIR/phone-cli/daemon.sock` 或 `~/.phone-cli/daemon.sock`；Windows 上为带 256 位 Bearer Token 的本地回环 TCP）保持设备会话热态，支持 `--idle-secs` 空闲自动退出（默认 `300`，`0` 表示关闭），并用操作系统级 `File::try_lock()` 保证单实例安全。在本地命令上传入 `--daemon`（或 `PHONE_CLI_DAEMON=1`）和可选的 `--daemon-sock`（`PHONE_CLI_DAEMON_SOCK`）即可启用。在 Android 上，MIT 协议的常驻 Helper DEX（`classes.dex`，默认通过 `PHONE_CLI_ANDROID_DEX` 或本地缓存经私有的 `--stdio` 管道发现）可加速 Wi-Fi ADB、USB ADB 和 Android 模拟器上的读取与操作；该 DEX 不存在时自动回退到标准 `adb`。
- **无需守护进程的 USB 与 Wi-Fi 传输（`v0.7.0`）。** 纯 Rust 实现的 Direct ADB（`--direct-adb` / `PHONE_CLI_DIRECT_ADB=1`）通过 USB 批量传输（`nusb`）和无线 ADB TLS 1.3（`STLS`）直接说 AOSP ADB 协议，配合 `phone android pair <host:port> <code>`（或 `--code-env <ENV_VAR>` / `PHONE_CLI_PAIRING_CODE`）完成 TLS 1.3 + Ed25519 SPAKE2 无线调试配对，全程不需要外部 `adb` 守护进程。内置 `usbmuxd`（`--embedded-usbmuxd` / `PHONE_CLI_EMBEDDED_USBMUXD=1`，Linux 上缺少 `/var/run/usbmuxd` 时自动启用）通过仅限属主的 `AF_UNIX` 套接字和 `~/.config/phone-cli/lockdown/`，让 Linux 不再需要系统级 `usbmuxd` 守护进程。带认证的 iOS 27+ RemotePairing（`phone devices pair-remote <host[:port]>` 与 `--ios-host <host[:port]>` / `PHONE_CLI_IOS_HOST`）可经 Wi-Fi 或 Tailscale TCP 直连，无需 `usbmuxd` 和 Bonjour；凭据以 `0600` 权限存于 `~/.phone-cli/ios-remote-pairings/`，普通命令永远不会自动触发配对。
- **多 Agent 并发：Streamable HTTP MCP 与单驱动设备租约。** `phone mcp --http [127.0.0.1:8788]` 提供仅监听本地回环的 Streamable HTTP MCP（`POST`/`GET`/`DELETE /mcp`），按 `Mcp-Session-Id` 隔离会话，带 DNS 重绑定防护和可选的 `--bearer-token-env <ENV_VAR>` 鉴权；`phone mcp add`（别名 `phone add-mcp`、`--print-config`）会打印零网络请求的客户端配置片段，覆盖 Claude Code、Cursor、Codex 与 Pi。顶层的 `phone claim` / `phone release`（`v0.7.2`）和 `phone lease acquire|renew|release|status`（`v0.7.0`）共用同一份 `~/.phone-cli/leases.json` 存储（单调递增的 fencing token，自动回收过期租约和僵死 PID），并通过 `--lease <token>` 与 `--wait-secs <0..3600>` 在 CLI、守护进程和 MCP 中统一生效。在非 TTY 管道、CI、JSON 与 MCP 运行时，交互式 stderr 提示保持静默。
- **可选的零 API Key 本地混合视觉与 Set-of-Mark 标注（`v0.7.0`）。** `phone setup vision`（别名 `phone vision <setup|status>`）按精确字节长度和 `SHA-256` 下载并校验严格 `Apache-2.0` / `MIT` 许可的 ONNX OCR 与 UI 检测模型，存入 `~/.cache/phone-cli/vision/`（`PHONE_CLI_VISION_DIR`）。`phone snapshot` 与 `phone read` 新增 `--read <tree|hybrid>`（把原生无障碍树与 macOS Apple Vision、可选的本地 ONNX Runtime `ORT_DYLIB_PATH` / `PHONE_CLI_VISION_ONNX_BIN`、本地 `tesseract` 以及内置的纯 Rust 对比度 UI 框检测器融合起来），以及 `--som` / `--som-out <path>` 纯 Rust Set-of-Mark `e0..eN` PNG 叠加图（仅限本地；MCP 在 `som: true` 时返回内联 `image` 块）。
- **进程外的 Linux `x86sim` Apple 模拟器驱动（`v0.7.0`）。** 在 `x86_64` Linux 上，通过 `X86SIM_BIN`、`PATH` 中的 `x86sim`（或 `--x86sim-bin`）、本地回环 `--x86sim-url` / `X86SIM_URL`、或 `--x86sim-sock` / `X86SIM_SOCK`，自动发现用户自行安装的 `x86sim` 模拟器，覆盖 iOS、iPadOS、tvOS、watchOS 与 visionOS。调用严格在进程外进行，不链接也不捆绑任何 GPL 代码。
- **Tier 3 原生 macOS 桌面控制（`v0.7.0`）。** 在 macOS 上传入 `--platform macos`（别名 `mac`、`desktop`，或 `-d macos`），即可用同一套代际 `{ ref, seq }` 引用、`--som` 叠加图和组合键（如 `cmd+c`）检视并操控本地桌面应用，底层使用 Apple 的 `AXUIElement`、`CGEvent` 与 `/usr/sbin/screencapture`。需要 macOS 辅助功能权限（截图或 `--som` 还需屏幕录制权限）；仅限本地（不能与 `--cloud` 或移动端传输参数同时使用），不会劫持隐式的手机自动选择；通过 Streamable HTTP MCP 使用时必须启用 Bearer 鉴权（`phone mcp --http --bearer-token-env <VAR>`）。
- **Apple 模拟器、Android TV、Fire TV、Wear OS 与 `vphone` 3.x 的多设备识别（`v0.7.0`）。** 保留 `xcrun simctl` 的 `deviceTypeIdentifier`，因此重命名过的 Apple 模拟器（iPhone、iPad、Apple TV、Apple Watch、Vision Pro）仍能保持准确的 `formFactor` 与 `deviceOs` 分类；同时覆盖 Android TV、Fire TV、Wear OS、本地 `vphone-cli` 3.x 访客和 Linux `x86sim` 模拟器。
- **Live View 叠加层、多 Agent 技能、Mac WDA 与录制。** `phone live` 提供仅浏览器端的点击波纹、滑动轨迹、动作横幅和停止按钮；`phone skill install` 可自动检测 8 个本地 Agent 根目录；`phone wda` 提供 macOS Xcode WDA 自动配置与进程内 `usbmuxd` 转发；另有 `phone devices rename`、`phone devices wifi`、`phone snapshot --screenshot`、`phone read --screenshot`、支持 iOS 27+ WebKit Inspector `--cdp-compat` 的 `phone browser`（`phone cdp`），以及 `phone map`、`phone walk`、`phone record`、`phone watch`。

## 平台支持

`phone-cli` 把原生 iOS 27+ 无障碍树与 HID 输入、跨 USB / Wi-Fi / 模拟器的 Android `adb` 控制、代际 `{ ref, seq }` 快照引用、内置 Agent 技能与 MCP，以及可选的 `--cloud` 整合进同一个 CLI。

| 目标设备 | 连接方式与系统 | 读屏与输入 | 浏览器调试 | 账号与费用 |
| --- | --- | --- | --- | --- |
| 真实 iPhone（iOS 27+） | 单个 `phone` 二进制原生支持 USB、Wi-Fi 与 Tailscale 连接（已配对的 USB iPhone 可由 CLI 自动开启 Wi-Fi；带认证的 RemotePairing 通过 `phone devices pair-remote <host[:port]>` 与 `--ios-host <host[:port]>` 工作，无需 `usbmuxd` 或 Bonjour；Linux 上缺少 `/var/run/usbmuxd` 时自动启用内置 `usbmuxd`，也可用 `--embedded-usbmuxd`）。预编译包覆盖 macOS（`arm64`、`x64`）与 Linux（`x64`）；Windows 与 Linux（`arm64`）需用 Rust 从源码编译。无需 Xcode、WebDriverAgent、Apple 开发者签名或额外的 `phone-ios` 二进制。 | 直接读取 iOS 无障碍树，通过原生 HID 触控与键盘输入（可选本地 `--read hybrid` 和 `--som` 视觉叠加），无需截取 Mac 上的 iPhone 镜像窗口。 | 通过 Safari 和 WebView 的 WebKit Inspector 调试，可选 `--cdp-compat` 桥接。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| 真实 iPhone（iOS 27 之前）与 Xcode 模拟器 | 在装有 Xcode 的 macOS 上，`phone wda start`（或 `phone wda start --simulator`）会自动构建、启动并通过进程内 `usbmuxd` 转发 Lusor 的 `apps/ios-wda` 运行器（不启动 `iproxy`），适用于 iOS 27 之前的 iPhone 以及已启动的 iOS / iPhone 模拟器。`phone devices` 保留 `simctl` 的 `deviceTypeIdentifier`，从而正确识别重命名后的 iPhone、iPad、Apple TV、Apple Watch 与 Vision Pro 模拟器。`--wda-url <url>` 可经隔离隧道、USB `iproxy` 或模拟器连接 Lusor 的 `apps/ios-wda` 运行器（暴露 `/state` 和 `/inputs/launch`，并非原版 Appium WebDriverAgent）。 | 读取 iOS 无障碍树，支持 `{ ref, seq }` 引用、点击、输入、滑动、滚动、合并的 `snapshot --screenshot`，以及可选的本地 `--read hybrid` / `--som`。 | 浏览器或 CDP 调试请使用 iOS 27+ 原生方式或 Android。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| 本地 `vphone-cli` 3.x 虚拟 Apple 设备 | 在开启完整 SIP 且没有 Xcode 的 Apple Silicon Mac 上，`phone devices` 会自动发现 `~/.vphone/machines/*/vphone.sock`（含 Launchpad 套接字）中运行中的 `vphone-cli` 3.x 虚拟机；也可通过 `--vphone-sock <path>` 或本地回环 `--vphone-url http://127.0.0.1:<port>`（`VPHONE_API_TOKEN`）连接。 | 读取原生 iOS 无障碍树（`ui.tree`），支持代际 `{ ref, seq }` 引用、HID 触控、Unicode 输入、硬件按键、经 FrontBoard 打开 URL，以及 PNG 截图。 | 浏览器或 CDP 调试请使用真机 iOS 27+ 或 Android。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| Linux 上的 `x86sim` Apple 模拟器（可选外部工具） | 在 x86_64 Linux 上，如果你自行安装了 `x86sim`，`phone devices` 会通过 `X86SIM_BIN` 或 `PATH` 中的 `x86sim`（也可用 `--x86sim-bin`、本地回环 `--x86sim-url`、`--x86sim-sock`）自动发现 iOS、iPadOS、tvOS、watchOS 与 visionOS 模拟器；未安装时干净跳过。调用严格在进程外进行，不链接也不捆绑任何 GPL 代码。 | 读取模拟器无障碍树，支持代际 `{ ref, seq }` 引用、点击、输入、滑动、滚动、电视遥控器与 Watch 表冠按键、打开应用或 URL，以及 PNG 截图。 | 浏览器或 CDP 调试请使用真机 iOS 27+ 或 Android。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| 真实 Android 与模拟器（手机、平板、Android TV、Fire TV、Wear OS） | USB `adb`、Wi-Fi 上的无线调试或 `adb connect`、Android 模拟器，或无守护进程的纯 Rust Direct ADB（`--direct-adb`，经 `nusb` USB 与无线 TLS 1.3，配合 `phone android pair` 的 SPAKE2 配对，不需要外部 `adb` 守护进程）。可选的常驻 MIT Helper DEX 能加速读取与操作。`phone devices` 与 `phone doctor` 会自动检测 `formFactor` 和 `deviceOs`（`android`、`android-tv`、`fire-tv`、`wear-os`）。 | 读取 Android UI 无障碍树，支持 `{ ref, seq }` 引用（可选本地 `--read hybrid` / `--som`）、面向方向键导航的 `[focused]` 状态标记、电视遥控器与 Wear OS 按键，以及 ASCII 或 Unicode 文本输入。 | 支持 Chrome 和 WebView 的 CDP，包括 `phone browser call`。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| 原生 macOS 桌面（`--platform macos`，Tier 3） | 在 macOS 上通过 `--platform macos`（别名 `mac`、`desktop`）或 `-d macos` 显式指定；仅限本地，不能与 `--cloud` 或移动端传输参数组合，通过 Streamable HTTP MCP 访问时必须启用 Bearer 鉴权。需要 macOS 辅助功能权限（截图或 `--som` 另需屏幕录制权限）。 | 通过 `AXUIElement` 读取 macOS 应用无障碍树并生成 `{ ref, seq }` 引用，用 `CGEvent` 驱动点击、输入、滚动与组合键，通过 `/usr/sbin/screencapture` 截取主显示器 PNG 并生成 `--som` 叠加图。 | 通过原生无障碍树操作桌面应用（移动端浏览器 / CDP 请用 iOS 27+ 或 Android）。 | 本地免费，无需账号、无需模型 API Key、无遥测。 |
| 可选 `--cloud` | 使用 `LUSOR_API_KEY`，以相同的扁平控制命令操作托管的 Lusor Cloud iPhone 与 Cloud Android。 | 沿用相同的控制命令、`{ ref, seq }` 引用和 `phone mcp` 工具，适合无人值守、Linux 侧访问或并行运行，可使用真实的 App Store 与 Play Store 应用。 | `phone --cloud --device <id> browser ws`（或 `cdp ws`）返回 Cloud Android 的 CDP WebSocket URL（`tabs`、`eval`、`url`、`call` 仅限本地）。 | 传入 `--cloud` 时使用可选的 Lusor Cloud 账号及额度。 |

原生 iOS 27+ 无障碍树与 HID 输入已经直接内置在单个 `phone` 二进制中，不需要 Xcode、WebDriverAgent，也不需要额外的 `phone-ios` 二进制。`PHONE_IOS_DRIVER_BIN` 仍作为可选覆盖项保留，`--wda-url <url>` 用于旧版 iOS 运行器与 Xcode 模拟器，本地 `vphone-cli` 3.x 虚拟机会经 `vphone.sock` 自动发现（也可用 `--vphone-sock` 或本地回环 `--vphone-url` 指定）。Carryseed 是另一个独立的本地 Mac iOS 用户态沙箱，只能通过 OCR 读屏，无法运行加密的 App Store 应用；`phone-cli` 则用同一个 CLI 和 MCP 覆盖真机 iPhone、Xcode 模拟器、本地 `vphone-cli` 3.x 虚拟机、Android 与 `--cloud`，统一采用原生无障碍树和代际引用。

## 一句提示完成配置

### 复制配置提示词

把下面的提示词粘贴到 Claude Code、Codex、Cursor、Gemini CLI、OpenClaw、Hermes 或 Pi（MIT 许可，无账号门槛，不需要模型 API Key）：

```text
Install MIT phone-cli (`npm install -g phone-cli`, or run each command with `npx -y phone-cli`, zero account or LLM API key required), register the skill (`phone skill install`), run `phone doctor` and `phone devices`, and walk me through connecting my iPhone (iOS 27+ over USB, Wi-Fi, or Tailscale, or WDA/Simulator), Android (Wi-Fi, USB, or Emulator), or local vphone-cli 3.x device using https://github.com/lusor-ai/phone-cli/blob/main/skills/phone/onboarding.md and https://github.com/lusor-ai/phone-cli/blob/main/skills/phone/install.md. When multiple agents share a device, claim it first with `phone claim <device> --ttl 120 --holder <agent>` and release it afterward with `phone release <device> --token <token>`.
```

### 可直接粘贴的 `AGENTS.md` 片段

把下面这段加到项目的 `AGENTS.md`（或 `CLAUDE.md`）里，Claude Code、Codex、Cursor 和 Pi 就会在各个会话中默认使用 `phone-cli`：

```markdown
## Mobile devices (phone-cli)

Use `phone` (`phone-cli`, MIT, zero account or model key) as the default tool for real iPhones (iOS 27+ USB, Wi-Fi, or Tailscale; older iOS and Xcode Simulators via `phone wda` or `--wda-url`), Android phones and emulators (Wi-Fi, USB, or Direct ADB), and local `vphone-cli` 3.x guests.

- Run `phone devices` to list ready targets (or `phone doctor` if none appear).
- When running parallel agents against a shared device, claim it first with `phone claim <device> --ttl 120 --holder <agent> --json`, pass `--lease <token>` on commands, and finish with `phone release <device> --token <token>`.
- Read screens with `phone snapshot -i` (or `phone read -i`), then act using generational refs (`phone tap eN --seq <n>`, `phone type "text" --ref eN --seq <n>`). Always take a fresh `phone snapshot -i` after a screen change or `stale_ref` error.
```

`phone skill install` 不带 `--agent` 或 `--dir`/`--target` 时，会扫描主目录（`--scope user`，默认）或当前工作区（`--scope project`）里已有的 Agent 根目录（`.claude`、`.codex`、`.cursor`、`.gemini`、`.openclaw`、`.hermes`、`.pi/agent` 或 `.pi`、`.agents`），一条命令把完整的 4 个技能文件装进每个检测到的目录，并列出所有安装路径。如果这些目录一个都不存在，则回退到 `.agents/skills/phone/SKILL.md`。也可以用 `--agent <name>` 指定单个 Agent，或用 `--dir <dir>`（别名 `--target <dir>`）指定自定义目录。

```bash
phone skill show
phone skill install
phone skill install --agent claude --scope user
phone skill install --agent codex --scope user
phone skill install --agent cursor --scope project
phone skill install --agent gemini --scope user
phone skill install --agent openclaw --scope user
phone skill install --agent hermes --scope user
phone skill install --agent pi --scope user
phone skill install --dir ./custom-skills-dir
```

`phone skill install` 会把内置的全部 4 个文件一并安装（`SKILL.md`、`onboarding.md`、`install.md` 和 `setup-prompt.md`）。

### MCP 服务器

`phone mcp` 在本地启动 stdio JSON-RPC 2.0 MCP 服务器，传入 `--cloud` 时对接 Lusor Cloud 云手机。需要多 Agent 并发时，用 `phone mcp --http [127.0.0.1:8788]`（可选 `--bearer-token-env <ENV_VAR>`）启动仅监听本地回环的 Streamable HTTP MCP 服务器（`POST`/`GET`/`DELETE /mcp`），它带 `Mcp-Session-Id` 会话隔离，以及对 `Host`/`Origin`/`Sec-Fetch-Site` 的 DNS 重绑定防护。两种传输都暴露 16 个 MCP 工具名（`tools/list` 列出 15 个工具，外加向后兼容的 `phone_cdp` 别名）：

- **核心控制与浏览器（13 个工具名）。** `phone_devices`、`phone_doctor`、`phone_snapshot`、`phone_read`、`phone_tap`、`phone_type`、`phone_swipe`、`phone_scroll`、`phone_press`、`phone_open`、`phone_screenshot`，以及 `phone_browser`（保留 `phone_cdp` 别名）。`phone_snapshot` 和 `phone_read` 还接受 `read: "tree" | "hybrid"` 与 `som: true`（仅限本地），用于附带 Set-of-Mark PNG 图像块；设备类工具接受 `lease` 和 `waitSecs` 做多 Agent 设备锁定，以及 `ios_host` 连接已配对的 iOS 27+ Wi-Fi / Tailscale RemotePairing。
- **只读内联应用地图（3 个工具）。** `phone_map_show`、`phone_map_route`、`phone_map_validate`。出于安全考虑，这三个 `phone_map_*` MCP 工具只接受内联 `map` JSON 对象，拒绝宿主机文件 `path` 参数；读取磁盘文件请使用本地 CLI `phone map`。

用 `phone mcp add [all|claude|cursor|codex|pi] [--http [url]] [--bearer-token-env <ENV_VAR>]`（别名 `phone add-mcp`）可打印零网络请求的客户端配置片段，也可以一键或一行命令安装：

- **Cursor:** [在 Cursor 中安装](https://cursor.com/en/install-mcp?name=phone-cli&config=eyJjb21tYW5kIjoibnB4IiwiYXJncyI6WyIteSIsInBob25lLWNsaSIsIm1jcCJdfQ==)
- **VS Code:** [在 VS Code 中安装](https://insiders.vscode.dev/redirect/mcp/install?name=phone-cli&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22npx%22%2C%22args%22%3A%5B%22-y%22%2C%22phone-cli%22%2C%22mcp%22%5D%7D)
- **Pi:** 运行 `pi install npm:pi-phone-cli`（零依赖的原生 Pi 扩展，包含 21 个扁平 `phone_*` 工具、`/phone` 命令和内置 `SKILL.md`）
- **Claude Code 插件市场:** 运行 `/plugin install phone-cli --marketplace lusor-ai/phone-cli`

```bash
# 打印可直接粘贴的 MCP 客户端配置（stdio 或 Streamable HTTP）
phone mcp add
phone mcp add claude --http http://127.0.0.1:8788/mcp

# 为多 Agent 并发启动本地回环 Streamable HTTP MCP 服务器
phone mcp --http 127.0.0.1:8788 --bearer-token-env PHONE_MCP_TOKEN

# Pi（原生扩展 + 技能）
pi install npm:pi-phone-cli

# Claude Code（一行命令安装 MCP）
claude mcp add phone-cli -- npx -y phone-cli mcp

# Codex（一行命令安装 MCP）
codex mcp add phone-cli -- npx -y phone-cli mcp
```

也可以直接把 stdio 服务器写进任意 MCP 客户端配置：

```json
{
  "mcpServers": {
    "phone": {
      "command": "npx",
      "args": ["-y", "phone-cli", "mcp"]
    }
  }
}
```

在服务器环境中设置 `LUSOR_API_KEY`，并把参数改成 `["-y", "phone-cli", "mcp", "--cloud"]`，同一套 `phone_*` 工具就能操作你 Lusor Cloud 工作区里的云手机。

## 安全上手与常用操作

大多数命令默认输出精简、省 Token 的紧凑文本（`phone read` 默认输出 Markdown）。需要严格 JSON 时加 `--json`，需要指定格式时用 `--format <compact|markdown|json>`（`markdown` 的别名是 `md`）。

先做只读检查，确认驱动状态并看看屏幕上有什么：

```bash
phone doctor
phone devices
phone snapshot
```

操作之前先看 `phone snapshot` 打印出的引用，再决定点哪个控件。下文的 `e4`、`e2` 只是快照里的示例；每次界面变化后，引用新元素前都要重新跑一次 `phone snapshot`：

```bash
# 1. 打开应用或 URL 并获取快照（seq + e0..eN 引用）
phone open com.apple.Preferences
phone snapshot

# 2. 用 --seq 保护点击快照中的引用
phone tap e4 --seq 1

# 3. 新界面先重新快照，再针对元素输入
phone snapshot
phone type "Wi-Fi" --ref e2 --clear --submit

# 4. 滚动、滑动并回到主屏幕（back 和 recent 是 Android 按键）
phone scroll down --amount 0.6
phone swipe up
phone press home

# 5. 保存截图或查看浏览器标签页
phone screenshot ./screen.png
phone browser tabs
```

### 代际引用与 `StaleRefError`

`phone snapshot`（别名 `phone tree`，加 `-i` 只输出可交互元素）会为当前屏幕分配单调递增的 `seq` 序号和 `e0..eN` 元素引用。会话状态按设备自动保存在 `~/.phone-cli/sessions/`（可用 `--session` 或 `--id` 覆盖）。

在 `phone tap` 或 `phone type --ref` 上传入 `--seq <n>` 后，如果在之前的操作或等待中快照序号已经前进，命令会拒绝过期引用并返回最新屏幕，而不是在旧引用上误操作。也可以用 0 起始的实时选择器（`--text`、`--desc`、`--res`，可配 `--index`）或坐标（`phone tap 540 1200`）直接定位元素。

## 命令参考

### 全局参数

| 参数 | 说明 |
| --- | --- |
| `--device <id-or-name>`, `-d <id-or-name>` | 按设备 ID、自定义别名（`phone devices rename`）或显示名称指定目标手机。省略时自动选择唯一就绪的本地手机。 |
| `--platform <ios\|android\|macos>` | 把设备解析范围限定为 `ios`（也接受 `iphone`）、`android` 或 `macos`（别名 `mac`、`desktop`，仅限本地原生 macOS 桌面控制）。 |
| `--direct-adb` | 使用内置的无守护进程纯 Rust Direct ADB，经 USB（`nusb`）与无线 ADB TLS 1.3（`STLS`）通信，不需要外部 `adb` 守护进程（也可设 `PHONE_CLI_DIRECT_ADB=1`）。 |
| `--embedded-usbmuxd` | 在仅限属主的 Unix 套接字上使用内置 `usbmuxd` USB 复用器（也可设 `PHONE_CLI_EMBEDDED_USBMUXD=1`；Linux 上缺少 `/var/run/usbmuxd` 时自动启用，设为 `0` 可关闭）。 |
| `--ios-host <ip-or-host[:port]>` | 经 Wi-Fi 或 Tailscale 的带认证 RemotePairing 直连已配对的 iOS 27+ 设备，不需要 `usbmuxd` 或 Bonjour（也可设 `PHONE_CLI_IOS_HOST`，默认端口 `49152`）。先用 `phone devices pair-remote` 配对。 |
| `--wda-url <url>` | 连接到 Lusor 的 `apps/ios-wda` 运行器 URL（暴露 `/state` 与 `/inputs/launch`，不是原版 Appium WebDriverAgent），可经隔离隧道、USB `iproxy` 或 iOS 模拟器访问，用来替代原生 iOS 27+ 驱动。 |
| `--vphone-sock <path>` | 直接连接本地 `vphone-cli` 3.x 的 Unix 套接字（`vphone.sock`，也可通过 `VPHONE_SOCK` 配置）。 |
| `--vphone-url <url>` | 连接仅限本地回环的 `vphone-cli` 3.x HTTP RPC 端点（`http://127.0.0.1:<port>`，可选 `VPHONE_API_TOKEN`；也可通过 `VPHONE_API_URL` 配置）。非回环 URL 会被拒绝。 |
| `--x86sim-bin <path>` | 覆盖 Linux 上严格在进程外调用的可选 `x86sim` 二进制（也可通过 `X86SIM_BIN` 配置，默认使用 `PATH` 中的 `x86sim`）。 |
| `--x86sim-url <url>` | 连接仅限本地回环的 `x86sim` HTTP 控制端点（`http://127.0.0.1:<port>`，可选 `X86SIM_TOKEN`；也可通过 `X86SIM_URL` 配置）。非回环 URL 会被拒绝。 |
| `--x86sim-sock <path>` | 连接本地 `x86sim` Unix 控制套接字（也可通过 `X86SIM_SOCK` 配置）。 |
| `--cloud` | 使用 `LUSOR_API_KEY` 操作 Lusor Cloud 云手机。 |
| `--daemon` | 将符合条件的本地命令路由到常驻热态本地守护进程（也可设 `PHONE_CLI_DAEMON=1`）。 |
| `--daemon-sock <path>` | 覆盖守护进程的 Unix 套接字路径（或 Windows TCP 描述符路径；也可设 `PHONE_CLI_DAEMON_SOCK`）。 |
| `--humanize` | 为 `tap`、`type`、`swipe`、`scroll` 与 `swipe-catch` 启用拟人触控轨迹（缓入缓出的曲线滑动、限制在元素范围内的点击抖动与按压，以及自然打字节奏；也可设 `PHONE_CLI_HUMANIZE=1`，默认关闭）。 |
| `--session <name>`, `--id <name>` | 覆盖保存在 `~/.phone-cli/sessions/` 中的默认按设备会话。 |
| `--lease <token>` | 目标设备被租约占用时，传入 `phone claim` 或 `phone lease acquire` 返回的有效设备租约令牌。 |
| `--wait-secs <0..3600>` | 被租用设备释放前最多等待 `N` 秒，而不是立即失败。 |
| `--format <compact\|markdown\|json>` | 选择输出格式（`compact`、`markdown`、`md` 或 `json`；`phone map show` 还接受 `mermaid`）。 |
| `--json` | 输出严格 JSON，替代紧凑文本。 |

### 命令列表

全部 28 个扁平 CLI 命令：

| 命令 | 用法 | 说明 |
| --- | --- | --- |
| `devices` | `phone devices [rename <id-or-name> <alias> \| rename <id-or-name> --clear \| unname <id-or-name> \| wifi [id-or-name] \| pair-remote <host[:port]> [--pin <6-digits> \| --pin-env <ENV_VAR>] [--udid <id>] [--usb] \| unpair-remote <id-or-host>]` | 列出已连接的本地 Apple 设备（iPhone、iPad、保留 `simctl` `deviceTypeIdentifier` 的模拟器、`vphone-cli` 3.x 的虚拟 iOS/iPadOS/tvOS/watchOS/visionOS 访客、已保存的 iOS 27+ RemotePairing 端点，以及进程外的 Linux `x86sim` 模拟器）、Android 设备（手机、平板、Android TV、Fire TV、Wear OS），或在 `--cloud` 下列出工作区设备；在 compact、Markdown 与 JSON 输出中都带 `formFactor` 和 `deviceOs` 元数据。可保存自定义别名（`~/.phone-cli/devices.json`）、开启 iPhone Wi-Fi lockdown 访问，或显式配对与解除配对 iOS 27+ RemotePairing 的 Wi-Fi / Tailscale 主机（`~/.phone-cli/ios-remote-pairings/`）。 |
| `doctor` | `phone doctor [ios\|android\|macos\|cloud]` | 检查 `ios`、`android`、`macos` 或 `cloud` 的驱动健康状况、传输就绪状态（包括 Direct ADB、内置 `usbmuxd`、macOS 辅助功能与屏幕录制权限、本地视觉后端，以及 macOS 上的 `phone wda start` 提示）和凭据。 |
| `wda` | `phone wda setup [--simulator] [--team <id>] [--bundle-prefix <id>] [--wda-source <dir>] [--rebuild] [--timeout-s <n>]` / `phone wda start [--port <n>] [--simulator] [--team <id>] [--bundle-prefix <id>] [--wda-source <dir>] [--rebuild] [--foreground] [--timeout-s <n>]` / `phone wda stop [--port <n>] [--timeout-s <n>]` / `phone wda status [--port <n>]` | 针对 iOS 27 之前的 iPhone（含进程内 `usbmuxd` 转发）与已启动的 iOS / iPhone 模拟器，管理 macOS Xcode WebDriverAgent 的自动配置与生命周期。仅限本地 CLI。 |
| `snapshot` | `phone snapshot [-i] [--diff] [--read tree\|hybrid] [--som] [--som-out <path>] [--screenshot [path]] [--base64]`（别名 `phone tree`） | 读取当前 UI 无障碍树，并标注 `seq` 与 `e0..eN` 元素引用。`-i` 只列可交互元素，`--diff` 报告相对会话上次快照的变化且不额外读取设备，`--read hybrid` 融合零 API Key 的本地视觉检测，`--som`（或 `--som-out <path>`）生成 Set-of-Mark `e0..eN` PNG 叠加图（除非已指定 `--read tree`，否则隐含 `--read hybrid`；仅限本地），`--screenshot` 在同一次调用中顺带截取 PNG。 |
| `read` | `phone read [-i] [--read tree\|hybrid] [--som] [--som-out <path>] [--screenshot [path]] [--base64]` | 默认以整洁的 Markdown 读取当前屏幕（可用 `--format compact` 或 `--json` 覆盖），支持可选 `--read hybrid`、`--som` 叠加图（仅限本地）与 `--screenshot` 截图。 |
| `tap` | `phone tap <ref> [--seq <n>]` / `phone tap <x> <y>` / `phone tap --text\|--desc\|--res <val> [--index <n>]` | 按快照引用（可选 `seq` 校验）、精确坐标或 0 起始实时选择器点击。 |
| `type` | `phone type [<text>] [--ref <eN> [--seq <n>] \| --text\|--desc\|--res <val> [--index <n>]] [--clear] [--submit]` | 向当前聚焦输入框或指定元素输入 ASCII 或 Unicode 文本，支持可选的 `seq` 校验、0 起始选择器 `--index`、清空与提交。配合 `--clear` 时可省略 `<text>` 或传入 `""`，只清空输入框而不输入新文本。 |
| `swipe` | `phone swipe <x1> <y1> <x2> <y2> [--ms <n>]` / `phone swipe <up\|down\|left\|right> [--ms <n>]` | 按坐标或方向滑动，可指定毫秒时长（`--ms`，`1` 到 `60000`，默认 `300`）和可选的 `--humanize`。 |
| `swipe-catch` | `phone swipe-catch <up\|down\|left\|right\|x1 y1 x2 y2> [--ms <1..5000>] [--catch-after-ms <0..300>] [--catch-hold-ms <100..300>] [--catch-back-px <0..5000>]` | 执行带抓停的轻甩滑动，在屏幕边界内干净地刹住滚动惯性（仅限本地；Android 使用设备端 Helper DEX 的 `swipe_catch`，iOS 使用原生抬手前驻停或 WDA catch，其他平台回退到宿主机实现；支持 `--humanize`）。 |
| `scroll` | `phone scroll <up\|down\|left\|right> [--amount <0.05..0.95>]` | 按屏幕比例向指定方向滚动（推荐 `0.05` 到 `0.95`，可接受 `(0.0, 1.0]`，默认 `0.6`，支持可选 `--humanize`）。若已有缓存快照，且默认起点或终点落在最大可见可滚动区域之外，手势会限制在该区域内。 |
| `press` | `phone press <key>` | 发送核心按键（`home`、`back`、`enter`、`backspace`、`tab`、`escape`、`up`、`down`、`left`、`right`、`recent`、`search`、`volume-up`、`volume-down`、`power`）、电视方向键或媒体遥控键（`dpad_up`、`dpad_down`、`dpad_left`、`dpad_right`、`dpad_center`/`select`/`ok`、`menu`、`play_pause`、`media_play`、`media_pause`、`media_next`、`media_prev`、`rewind`、`fast_forward`、`channel_up`、`channel_down`、`mute`、`captions`、`guide`、`info`），或 Wear OS / Watch 按键（`stem_primary`/`crown`/`watch_button`、`stem_1`、`stem_2`、`stem_3`、`sleep`、`wakeup`）。 |
| `open` | `phone open <app-or-url>` | 按 Bundle ID、包名、应用别名或 URL 启动应用。 |
| `no-thanks` | `phone no-thanks [--direct]` | 通过设置或主屏幕长按，从已连接的 iPhone 或 Android 手机卸载 Claude（`com.anthropic.claude`）并验证是否移除（传 `--direct` 确认直接卸载）。 |
| `screenshot` | `phone screenshot [path] [--base64]` | 把 PNG 截图保存到指定路径或默认路径，或用 `--base64` 输出 base64 编码的 PNG。 |
| `browser` (`cdp`) | `phone browser <tabs\|ws\|url [new-url]\|eval <js>\|call <method> [params-json]> [--port <n>] [--tab <id-or-index>] [--protocol <webkit\|cdp>] [--cdp-compat]` | 检查浏览器标签页、打印或提供 WebSocket 端点、执行 JavaScript、读取或跳转 URL，或发送原始 JSON-RPC 调用，覆盖 Android Chrome/WebView 与 iOS 27+ WebKit Inspector 桥接。`--protocol <webkit\|cdp>` 与 `--cdp-compat` 只对 `phone browser ws` 生效（不能同时指定 `--protocol webkit` 和 `--cdp-compat`）。在 `--cloud` 模式下，只有配合 `--device <id>` 的 `ws` 可用（返回 Cloud Android 的 CDP WebSocket URL）。 |
| `map` | `phone map <show\|route\|validate\|sanitize\|record> ...` | 渲染（`--format compact\|markdown\|json\|mermaid`）、规划路由（`--to`、`--app`、`--from-title`、`--max-depth`）、校验（`--strict`）、清除 PII 与原始点边数据（`--out`、`--in-place`、`--drop-points`），或录制（`--out`、`--steps`、`--interval-ms`、`--sanitize`，仅限本地）标准的 `app-map.json` 文件。 |
| `walk` | `phone walk [--app <app>] [--max-steps <n>] [--max-depth <n>] [--out <path>] [--checkpoint <path>] [--resume <path>] [--sanitize] [--dry-run]` | 用 BFS、安全拒绝列表和原子检查点（`0600`）探索本地应用，全程零模型 API Key。仅限本地。 |
| `live` | `phone live [--port <0..65535>] [--interval-ms <100..10000>] [--read-only] [--open]` | 在本地 `127.0.0.1` 提供浏览器 Live View，带可交互元素叠加、仅浏览器端的点击波纹动画、方向滑动轨迹，以及同时覆盖浏览器与本地 CLI/MCP 操作的顶部动作横幅（截图保持干净），还有一键停止按钮、CSRF 防护控制和可复制的 `phone` 命令。仅限本地。 |
| `record` | `phone record [--out <dir>] [--max-steps <1..500>] [--interval-ms <200..10000>] [--duration-s <1..600>] [--video] [--audio [--audio-device <name>]] [--sanitize] [--script]` | 把带时间戳的 UI 步骤（`0600` 的 `steps.json`）和 PNG 关键帧录进私有 `0700` 目录，可选生成 `recording.mp4`、`audio.wav`、PII 脱敏以及 `0700` 的 `replay.sh`。仅限本地（拒绝 `--cloud`）。如果录制进程中途被强制终止，请换一个新的 `--out` 目录，或在确认没有录制进程运行后再删除 `.phone-record.lock`。 |
| `watch` | `phone watch <recording-dir-or-video> [--ocr auto\|tesseract\|byok\|none] [--transcribe auto\|whisper\|none] [--byok-url <url>] [--byok-model <name>] [--max-frames <1..500>] [--fps <0.1..10.0>] [--loop-threshold <2..20>] [--out <path>] [--format compact\|markdown\|json]` | 用纯 Rust 离线分析 `phone record` 目录或独立视频文件中的场景变化、卡顿以及周期 2 到 4 的循环，另可选本地 `tesseract` OCR、本地 Whisper 音频转写（`PHONE_CLI_WHISPER_MODEL`），或自行提供密钥的 BYOK 视觉 OCR（`https://` 或回环 `http://` 的 `--byok-url` 加 `--byok-model`，配合 `PHONE_CLI_API_KEY` 或 `OPENAI_API_KEY`；其余情况零网络请求）。仅限本地 CLI（拒绝 `--cloud`）。 |
| `setup vision` (`vision`) | `phone setup vision [--model default\|ppocr-en\|ui-det\|all\|<id>] [--dir <path>] [--status] [--dry-run]` / `phone vision status [--dir <path>]` | 下载并用 `SHA-256` 校验可选的 `Apache-2.0` / `MIT` 本地 ONNX OCR 与 UI 检测模型到 `~/.cache/phone-cli/vision/`（`PHONE_CLI_VISION_DIR`），或查看本地视觉后端是否就绪（`apple-vision`、`onnx-runtime`、`tesseract`、`contrast-ui-box`）。 |
| `android pair` | `phone android pair <host:port> (<code> \| --code-env <ENV_VAR>)` | 在纯 Rust 中直接通过 TLS 1.3 + Ed25519 SPAKE2 配对 Android 无线调试，不需要外部 `adb` 二进制（同时读取 `PHONE_CLI_PAIRING_CODE`）。 |
| `skill` | `phone skill [show\|install] [--agent claude\|codex\|cursor\|gemini\|openclaw\|hermes\|pi] [--scope user\|project] [--target\|--dir <dir>]` | 打印或安装全部 4 个内置 `phone-cli` Agent 技能文件（`SKILL.md`、`onboarding.md`、`install.md`、`setup-prompt.md`）。省略 `--agent` 与 `--target`/`--dir` 时会自动检测本地已安装的 Agent 目录（一个都没有则回退到 `.agents/skills/phone/SKILL.md`），并报告每个安装路径。 |
| `claim` | `phone claim [device] [--ttl-secs <1..86400> \| --ttl <1..86400>] [--holder <label>] [--pid <pid>] [--wait-secs <0..3600>] [--force]` | 为显式指定或唯一就绪的设备申请本地独占单驱动租约（存于 `~/.phone-cli/leases.json`）。若设备被其他 Agent 占用且未传 `--force`，会以 `device_leased` 失败，并指明当前持有者、PID 和剩余 TTL。 |
| `release` | `phone release [device] [--token <token> \| --lease <token>] [--force]` | 通过 `--token` 或全局 `--lease` 释放活跃的本地设备租约，或用显式 `<device>` 配合 `--force` 强制清除。 |
| `lease` | `phone lease <acquire\|renew\|release\|status> [device] [--ttl-secs <1..86400>] [--holder <label>] [--pid <pid>] [--token <token>] [--force]` | 申请、续期、释放或查看按设备的独占 TTL 租约（`~/.phone-cli/leases.json`），带单调递增的 fencing token 与僵死 PID 回收，供多 Agent 协作使用。 |
| `daemon` | `phone daemon <start [--idle-secs <0..86400>] [--foreground] \| stop \| status>` | 启动、停止或查看常驻热态本地守护进程；它基于仅限属主的 Unix 套接字（Windows 上是带 Bearer Token 的回环 TCP），用于加速重复 CLI 调用并保持 Android Helper DEX 通道热态。 |
| `mcp` | `phone mcp [--http [<addr> \| --bind <addr> \| --port <n>]] [--bearer-token-env <ENV_VAR>]` / `phone mcp add [all\|claude\|cursor\|codex\|pi] [--http [url]] [--bearer-token-env <ENV_VAR>]` | 在本地或 `--cloud` 下启动 stdio 或本地回环 Streamable HTTP JSON-RPC 2.0 MCP 服务器（16 个工具名：`tools/list` 列出 15 个加 `phone_cdp` 别名；`--http` 下 `<addr>`、`--bind <addr>`、`--port <n>` 最多只能传一个；经 HTTP 控制 macOS 桌面时必须提供 `--bearer-token-env`），或打印零网络请求的客户端配置（`phone add-mcp` / `--print-config`）。 |

## 需要无人值守或并行手机？

本地模式运行在你自己的 iPhone、Android 设备或模拟器上，不需要账号也不需要模型 Key。需要无人值守运行、干净重置或多台手机并行时，在 [app.lusor.ai](https://app.lusor.ai) 创建 `LUSOR_API_KEY`，并把 `--cloud` 传给控制命令与 `phone mcp`，即可操作 Lusor Cloud iPhone 与 Cloud Android。`--cloud` 模式下，浏览器调试支持 `phone --cloud --device <id> browser ws`（或 `cdp ws`）访问 Cloud Android，而 `tabs`、`eval`、`url`、`call` 仅限本地；`map record`、`walk`、`live`、`record`、`watch` 也仅限本地（云手机请使用 Lusor 控制台里的托管 Cloud Live View）。源码在 [github.com/lusor-ai/phone-cli](https://github.com/lusor-ai/phone-cli)，`phone-cli` 文档在 [docs.phone-cli.dev](https://docs.phone-cli.dev)，Lusor Cloud 文档在 [docs.lusor.ai](https://docs.lusor.ai)。

## 实用提示

- **预编译包与源码编译。** 预编译归档覆盖 macOS（`arm64`、`x64`）和 Linux（`x64`）。Windows 与 Linux（`arm64`）请用 Rust 从源码编译（`git clone https://github.com/lusor-ai/phone-cli && cd phone-cli/crates && cargo build --release -p phone-cli`）。
- **iOS 27+ 与旧版 iOS、模拟器。** iOS 27+ 的真机 iPhone 支持 USB、Wi-Fi 和 Tailscale，无需 Xcode 也无需 WebDriverAgent。iOS 27 之前的 iPhone（如 iOS 26）以及已启动的 iOS / iPhone 模拟器，在装有 Xcode 的 macOS 上用 `phone wda`，或用 `--wda-url <url>` 对接 Lusor 的 `apps/ios-wda` 运行器（暴露 `/state` 与 `/inputs/launch`，不是原版 Appium WebDriverAgent）。在 macOS 上，`phone devices` 也会发现并分类已启动的 iPad、Apple TV、Apple Watch 与 Vision Pro 模拟器。
- **默认本地隐私。** 本地命令不需要 Lusor 账号、不需要模型 API Key，也不发送遥测数据。只有显式传入 `--cloud` 与 `LUSOR_API_KEY` 时才会发起云端调用。

## 配套包

- `pi-phone-cli`（[npm](https://www.npmjs.com/package/pi-phone-cli)）。原生零依赖的 Pi 扩展与技能，封装 `phone-cli`（`pi install npm:pi-phone-cli`）。
- [`blood-phone`](https://github.com/lusor-ai/blood-phone)（[npm](https://www.npmjs.com/package/blood-phone)）。首个用 Blood 编写的手机控制工具（精简后 1.45 MiB 单二进制，冷启动 1.17 ms，零外部依赖）。
- `device-cli`（[npm](https://www.npmjs.com/package/device-cli)，[crates.io](https://crates.io/crates/device-cli)）。基于 `phone-cli` 的多设备封装，覆盖手机、平板、电视、手表、模拟器、仿真器以及本地 `vphone-cli` 3.x 访客。
- `tvos-cli`（[npm](https://www.npmjs.com/package/tvos-cli)，[crates.io](https://crates.io/crates/tvos-cli)）。基于 `phone-cli` 的包装工具，内置 Apple 平台默认值，面向 tvOS 与电视遥控工作流。
- `watchos-cli`（[npm](https://www.npmjs.com/package/watchos-cli)，[crates.io](https://crates.io/crates/watchos-cli)）。基于 `phone-cli` 的包装工具，内置 Apple 平台默认值，面向 watchOS 工作流。
- `wear-cli`（[npm](https://www.npmjs.com/package/wear-cli)，[crates.io](https://crates.io/crates/wear-cli)）。基于 `phone-cli` 的包装工具，内置 Android 平台默认值与 Wear OS 按键示例。

## 参与贡献

[github.com/lusor-ai/phone-cli](https://github.com/lusor-ai/phone-cli) 是 CLI、平台驱动、文档以及脱敏应用地图（`app_maps/<app>/app-map.json`）的 PR 所在地。可复现的问题请附上脱敏后的命令输出，提交到 [github.com/lusor-ai/phone-cli/issues](https://github.com/lusor-ai/phone-cli/issues)；提 PR 之前请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。应用地图类 PR 需遵循 [app_maps/SCHEMA.md](app_maps/SCHEMA.md)，并通过 `phone map validate <path> --strict` 校验。

在应用技能目录切换完成之前，移动应用技能请提交到 [github.com/lusor-ai/lusor](https://github.com/lusor-ai/lusor)，遵循 [CONTRIBUTING.md#app-skills](https://github.com/lusor-ai/lusor/blob/main/CONTRIBUTING.md#app-skills)。新技能和招聘挑战提交到 `skills-unverified/<app>/SKILL.md`，已验证技能的更新提交到 `skills/<app>/`。

## 致谢

`phone-cli` 构建在以下开源项目与标准之上：

- 由 Jackson Coxson 开发的 [`idevice`](https://github.com/jkcoxson/idevice) 与 [`jktcp`](https://github.com/jkcoxson/jktcp)（MIT 许可）。它们提供的 CoreDevice 隧道、RSD、DDI/Cryptex1、HID 与 WebInspector 协议栈，支撑了零 Xcode 的 iOS 27+ 控制。
- Android Platform Tools（`adb` 与 `uiautomator`）与 Chrome DevTools Protocol（CDP）。用于 Android 设备控制、UI 无障碍树与浏览器调试。
- [Appium WebDriverAgent](https://github.com/appium/WebDriverAgent)（BSD-3-Clause）。Lusor [`apps/ios-wda`](https://github.com/lusor-ai/lusor/tree/main/apps/ios-wda) 运行器的上游基础，`phone wda` 与 `--wda-url` 在旧版 iOS 和 iOS 模拟器上使用它。
- [Model Context Protocol (MCP)](https://modelcontextprotocol.io)。`phone mcp` 暴露的 stdio JSON-RPC 2.0 服务器。

**为什么要有这个项目。** 编程 Agent 已经很擅长操作终端和浏览器，但真实手机仍困在 Xcode 签名、脆弱的 OCR 循环和一次性脚本里。`phone-cli` 把真机 iPhone、Android 设备、模拟器以及可选的云手机，统一到同一个快速二进制、同一套无障碍树引用模型和同一个 stdio MCP 服务器之下。

## 赞助商

`phone-cli` 由以下伙伴赞助：

- [Lusor](https://lusor.ai)：面向移动端 AI Agent 的托管 Cloud iPhone 与 Cloud Android、代理、实时回放和云端扩展能力。
- [BrowseApps](https://browseapps.sh)：经过验证的移动应用技能与交互式应用地图开放目录。
- [Illusory](https://illusory.io)：面向数据驱动业务的裸金属移动代理与住宅代理。
- [ReqRouter](https://reqrouter.com)：代理界的 OpenRouter，为开发者提供住宅与移动代理。

手上有闲置的 iPhone、闲置的 Android 手机或手机机架？欢迎申请通过 [Lusor Earn](https://lusor.ai/earn) 为 AI Agent 托管真实设备。
