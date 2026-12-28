# RD Pool · 团队跳板机调度台

基于 **Rust + Tauri 2** 的 Windows 桌面工具。第一个功能聚焦团队共用的 Windows 跳板机：导入机器列表（IP、用户名、密码），自动检测机器是否空闲，空闲时一键打开 Windows 自带的远程桌面（`mstsc.exe`）并自动登录。

> 截图中的机器名称、IP、账号均为示例数据，IP 使用 RFC 5737 文档保留地址。

![主界面](docs/screenshot-main.png)

## 功能特性

- **机器列表导入**：支持 CSV / TSV / JSON / TXT，支持拖拽文件、原生文件选择和粘贴文本；导入前先校验并预览，可识别无效行、文件内重复 IP 和已存在机器。
- **重复处理**：已存在的 IP 可选择“跳过”（保留原账号密码）或“覆盖”（更新账号、密码与名称）。
- **自动空闲检测**：应用启动、导入、编辑后自动检测；每 60 秒自动刷新；也支持单台重测和“全部检测”。
- **清晰的状态反馈**：
  - `空闲`：RDP 端口可达，且未检测到任何用户登录会话；
  - `使用中`：检测到活动、已连接或已断开未注销的用户会话，并列出账号、会话类型与状态；
  - `离线`：TCP 3389 超时或被拒绝，并说明原因；
  - `待确认`：端口可达但无法读取会话（如 RPC 被拦截、账号无查询权限），显示原因，并允许确认后“仍要连接”；
  - `本机连接中`：本机已通过本工具打开该机器的远程桌面。
- **一键自动打开远程桌面**：点击空闲机器的“连接”，自动写入临时 Windows 凭据并启动 `mstsc.exe`，无需再次输入密码。
- **凭据自动清理**：远程桌面窗口关闭后自动清理临时凭据；若该位置原本已有凭据会恢复原值；退出应用时也会清理。
- **凭据安全**：机器密码使用 Windows DPAPI（当前用户范围 + 应用熵）加密后保存在本机；密码不回显到界面，不导出，不写入日志。
- **桌面体验**：单实例运行、搜索与状态筛选、空状态引导、原生模态确认、操作结果 Toast 提示。

| 空状态 | 导入预览 |
| --- | --- |
| ![空状态](docs/screenshot-empty.png) | ![导入预览](docs/screenshot-import.png) |

## 快速开始

### 系统要求

- Windows 10 / 11 x64
- WebView2 Runtime（Windows 11 通常已自带；如缺失，安装程序会引导安装）
- 系统自带的远程桌面客户端 `mstsc.exe`（`C:\Windows\System32\mstsc.exe`）

### 安装或运行

发布包已发布到 [GitHub Releases](https://github.com/sk1p2next/rd-pool/releases/latest)，也可在源码构建后从本地 `release/` 目录获取：

| 文件 | 说明 |
| --- | --- |
| `RD-Pool-0.1.0-x64-setup.exe` | NSIS 安装包，当前用户安装，无需管理员权限 |
| `RD-Pool-0.1.0-x64-portable.exe` | 免安装便携版，直接双击运行 |

首次启动为空状态，点击“导入机器列表”或“手动添加一台”即可开始使用。示例文件见 `examples/`：

- `examples/machines.example.csv`
- `examples/machines.example.json`
- `examples/machines.example.txt`

## 使用指南

### 1. 导入或添加机器

支持三种导入方式：

1. 点击“导入机器” → “选择文件”（或把文件拖入导入弹窗）；
2. 在导入弹窗的“粘贴文本”页粘贴内容后点击“解析并预览”；
3. 点击“添加机器”手动录入。

导入预览会显示：格式、总条数、可导入、新增、已存在、无效、文件内重复；密码列只显示“已填写/未填写”，不回显明文。确认后点击“导入 N 台机器”。

### 2. 空闲状态如何判定

1. **端口探测**：使用 TCP 连接目标机器的 `3389` 端口，超时 2.5 秒。
   - 超时 → `离线`（机器可能关机，或网络/防火墙不通）；
   - 被拒绝 → `离线`（远程桌面可能未开启）；
   - 可达 → 继续第 2 步。
2. **远程会话查询**：使用所填用户名和密码调用 Windows 远程桌面会话 API（`WTSOpenServerW` / `WTSEnumerateSessionsW`，与 `qwinsta /server` 同源）读取登录会话，**无需在跳板机上安装任何程序**。整体查询最多等待 6 秒。
   - 未发现用户会话 → `空闲`；
   - 发现 `Active / Connected / ConnectQuery / Shadow / Disconnected / Idle` 状态的用户会话 → `使用中`（已断开但未注销的会话也算占用）；
   - 查询失败 → `待确认`，并给出原因与 Windows 错误码。

### 3. 让空闲检测生效的条件

| 条件 | 说明 |
| --- | --- |
| 跳板机已开启远程桌面 | TCP 3389 可访问 |
| RPC 可达 | 客户端到跳板机放行 TCP 135 与动态 RPC 端口范围，或启用对应的“远程服务管理 / WMI”防火墙规则 |
| 账号具备查询会话权限 | 通常为本地管理员或域管理员；普通账号可能只允许查询自己的会话 |
| 用户名格式 | 本地账号可只填 `Administrator`（或 `.\Administrator`）；域账号请填 `DOMAIN\用户名` 或 `用户名@域` |

如果目标环境不满足后两条，机器会显示 `待确认`，可以点击“仍要连接”，在确认提示后直接打开远程桌面；不会因为无法探测而完全阻断使用。

### 4. 一键连接与凭据生命周期

点击空闲机器的“连接”后，RD Pool 会：

1. 备份 Windows 凭据管理器中 `TERMSRV/<IP>` 的原有条目（如果存在）；
2. 写入本次连接所需的临时凭据（Generic 类型，`TERMSRV/<IP>`，用户名为界面填写的账号）；
3. 启动 `mstsc.exe /v:<IP>`，系统远程桌面自动读取该凭据完成登录；
4. 监听 `mstsc` 进程退出：退出后删除临时凭据，若之前有备份则恢复原条目，并自动重新检测该机器状态；
5. 退出 RD Pool 时清理所有由它写入的临时凭据。

密码不会出现在任何命令行参数或进程列表中。若应用被强制结束进程，临时凭据可能残留在 Windows 凭据管理器中，可手动删除 `TERMSRV/<IP>` 条目，或重新打开 RD Pool 后再正常退出。

### 5. 状态与操作对照

| 状态 | 是否允许连接 | 说明 |
| --- | --- | --- |
| 空闲 | 点击“连接”直接打开 | 一键启动 `mstsc` 并自动登录 |
| 使用中 | 不允许 | 避免接管或断开他人会话；可手动刷新后重试 |
| 离线 | 不允许 | 端口不可达；检查机器、网络或远程桌面服务 |
| 待确认 | 点击“仍要连接”并二次确认 | 探测受限，但可尝试连接 |
| 本机连接中 | 已连接（不可重复打开） | 关闭远程桌面窗口后自动清理并重新检测 |

本机连接期间，该行会暂时禁用重新检测、编辑和删除，避免凭据与会话状态不一致。

## 导入格式说明

### CSV / TSV（推荐）

带表头时列顺序不限，支持中英文列名：

```csv
ip,username,password,name,remark
192.0.2.10,Administrator,Example-Pass-01,研发跳板 A,示例数据
198.51.100.20,Administrator,"Example,Pass-03",测试跳板 C,密码含逗号时用双引号包裹
```

- 识别的列名别名：
  - IP：`ip`、`ipaddress`、`host`、`hostname`、`address`、`server`、`ip地址`、`地址`、`主机`、`主机ip`、`机器ip`、`服务器`
  - 用户名：`username`、`user`、`account`、`login`、`用户名`、`账号`、`帐号`、`用户`、`登录名`、`登陆名`
  - 密码：`password`、`pass`、`pwd`、`passwd`、`密码`、`口令`
  - 名称：`name`、`alias`、`label`、`title`、`名称`、`别名`、`备注名`、`机器名`
  - 备注：`remark`、`note`、`notes`、`comment`、`description`、`desc`、`备注`、`说明`
- 无表头时按 `IP,用户名,密码,名称,备注` 顺序解析（后两列可选）。
- 支持逗号、制表符（TSV）、分号分隔；以 `#` 开头的行视为注释。
- 密码不会做 trim（保留原始空格）；其余字段会去除首尾空白。
- 支持 UTF-8（含 BOM）与 GBK/GB18030 编码（Excel 另存的旧版 CSV 可直接导入）。

### TXT（空白分隔）

```txt
# 每行：IP 用户名 密码 [名称] [备注]
192.0.2.10 Administrator Example-Pass-01 研发跳板A 示例数据
```

- 以 `#` 开头的行会被忽略；
- 密码不能包含空格（需要时请改用 CSV 或 JSON）；
- 第 5 个字段之后的内容会合并为备注。

### JSON

```json
[
  {
    "ip": "192.0.2.10",
    "username": "Administrator",
    "password": "Example-Pass-01",
    "name": "研发跳板 A",
    "remark": "示例数据"
  }
]
```

- 顶层可为对象数组，或形如 `{ "machines": [...] }` 的对象（也支持 `list`、`items`、`data`、`servers`、`records` 字段）；
- 字段别名与 CSV 表头一致；密码为数字时会转成字符串。

### 校验与限制

- IP 仅支持 IPv4 地址；
- 单次最多导入 5000 条，文件最大 5 MB；
- 文件内重复 IP 只保留第一条，后续标记为“文件内重复”；
- 已存在的 IP 在导入时可选择跳过或覆盖；
- 覆盖模式下，文件中的名称为空时保留原名称，备注为空时保留原备注，账号与密码始终更新。

## 安全设计

- **静态加密**：每台机器的密码经 Windows DPAPI（`CryptProtectData`，当前用户范围，附加应用熵 `rd-pool.dpapi.v1`）加密后 Base64 存入 `machines.json`。
- **与当前 Windows 账户绑定**：把 `machines.json` 复制到其他账户或其他电脑无法解密，需要重新设置密码。
- **最小暴露**：`list_machines` 等命令只返回脱敏后的机器信息；密码不会返回前端，也不会回显在编辑表单。
- **临时凭据**：`TERMSRV/<IP>` 仅在远程桌面会话期间存在，会话结束或应用退出时清理/恢复原值。
- **导入源文件**：原始 CSV / JSON / TXT 文件本身仍含明文密码，导入完成后请妥善保管或删除。
- **不截获会话**：远程连接完全由系统 `mstsc.exe` 与 Windows 凭据管理器完成。

数据保存位置：`%APPDATA%\com.rdpool.desktop\machines.json`（损坏时会重命名为 `machines.corrupt-<时间戳>.json` 并以空列表启动，避免覆盖不可读数据）。

## 常见问题

**Q：机器一直显示“待确认”，原因有哪些？**
A：常见原因包括：目标 RPC 端口被防火墙拦截（错误码 1722 等）、账号无权查询远程会话（错误码 5）、用户名格式不匹配（错误码 1326 等）、或 RPC 查询超时。可以先按“让空闲检测生效的条件”放行端口/权限；暂时无法调整时可直接点“仍要连接”。

**Q：密码改了或机器列表来自另一台电脑？**
A：编辑机器并重新输入密码即可。DPAPI 数据与 Windows 账户绑定，跨账户/跨电脑无法解密，会提示重新设置密码。

**Q：远程桌面窗口关闭后，为什么凭据被删除了？**
A：这是设计行为：RD Pool 只在会话期间写入临时凭据。若该位置原本有凭据，会恢复原值，不会删除你原有的保存凭据。

**Q：如何彻底卸载？**
A：通过 Windows“设置 → 应用”卸载 RD Pool，或删除便携版 exe。用户数据位于 `%APPDATA%\com.rdpool.desktop`，卸载程序不会自动删除，可在确认不再需要后手动删除。

**Q：点击连接后没有弹出远程桌面窗口？**
A：查看界面右下角的错误提示；常见原因包括凭据管理器不可用、`mstsc.exe` 无法启动或本机已打开该机器会话。若 `mstsc` 窗口在后台，请检查任务栏。

## 开发与构建

### 技术栈

- 后端：Rust 2021、Tauri 2、`windows-sys`（DPAPI、Credential Manager、WTS API）、`csv`、`serde`、`encoding_rs`
- 前端：React 19、TypeScript、Vite 8、lucide-react
- 插件：`tauri-plugin-dialog`、`tauri-plugin-single-instance`

### 目录结构

```text
.
├── src/                       # React 前端
│   ├── App.tsx                # 状态编排：加载、探测、连接、事件、弹窗
│   ├── api.ts / types.ts      # Tauri 命令封装与类型
│   ├── components/            # 表格、统计卡、导入/表单/确认/帮助弹窗等
│   └── styles.css             # 设计令牌与全部样式
├── src-tauri/                 # Rust 后端
│   ├── src/lib.rs             # Tauri 命令与启动流程
│   ├── src/store.rs           # 加密存储、导入提交、增删改
│   ├── src/importer.rs        # CSV/TSV/JSON/TXT 解析与校验
│   ├── src/crypto.rs          # DPAPI 加解密
│   ├── src/probe.rs           # 端口探测 + WTS 远程会话查询
│   ├── src/wincred.rs         # 凭据管理器备份/写入/恢复
│   ├── src/rdp.rs             # 启动 mstsc、会话跟踪与清理
│   └── src/models.rs          # 数据模型与字段校验
├── examples/                  # 脱敏示例机器列表
├── docs/                      # 界面截图
└── release/                   # 本地发布产物（安装包、便携版与 SHA256 校验文件，不纳入 Git）
```

### 环境要求

- Windows 10 / 11 x64，已安装 WebView2 Runtime
- Rust 稳定版（MSVC 工具链，`x86_64-pc-windows-msvc`）
- Visual Studio Build Tools 2022：安装“使用 C++ 的桌面开发”工作负载（MSVC v143 + Windows 11 SDK）
- Node.js ≥ 20.19 或 ≥ 22.12（Vite 8 要求）与 npm

### 常用命令

```powershell
# 安装前端依赖
npm install

# 开发模式（Vite + Tauri）
npm run tauri dev

# 构建发布包（Windows 上生成 NSIS 安装包与可执行文件）
npm run tauri build

# 运行后端单元测试（需在 Windows 桌面会话中执行，会调用 WTS 与凭据管理器 API）
cargo test --manifest-path src-tauri/Cargo.toml
```

构建产物位置：

- 可执行文件：`src-tauri/target/release/rd-pool.exe`（使用 `--target x86_64-pc-windows-msvc` 时为 `src-tauri/target/x86_64-pc-windows-msvc/release/rd-pool.exe`）
- NSIS 安装包：`src-tauri/target/.../release/bundle/nsis/RD Pool_0.1.0_x64-setup.exe`

### 测试覆盖

后端 27 个单元测试覆盖：字段校验、DPAPI 加解密（含篡改拒绝）、凭据管理器写入/备份/恢复、CSV/TSV/TXT/JSON 解析、中文表头、GBK 解码、无效行与重复处理、预览与跳过/覆盖导入、加密落盘（明文不出现于文件）、损坏数据备份，以及 WTS 本地会话枚举与错误分类。

前端与真实应用的验证包括：Playwright 模拟 Tauri IPC 的 16 个界面状态/交互场景（空状态、列表、检测中、连接后本机态、会话结束、筛选、无结果、确认弹窗、表单校验、导入预览/粘贴、帮助等）；真实 `rd-pool.exe` 上的导入、检测、编辑、删除、强制连接、`mstsc` 启动、凭据写入/清理、退出清理与单实例验证。

## 已知限制（v0.1）

- 仅支持 IPv4 与默认 RDP 端口 `3389`；
- 空闲判定依赖目标机 RPC 与会话查询权限，探测失败时会退化为“待确认 + 手动确认连接”；
- 不提供团队级共享锁/租约或集中式服务端，团队协作依赖跳板机自身的会话状态；
- 仅管理本机当前 Windows 用户的凭据与数据，不提供导入/导出（避免密码离开本机）；
- 安装包未做代码签名，Windows SmartScreen 可能提示未知发布者；可右键“属性 → 解除锁定”或使用便携版。
