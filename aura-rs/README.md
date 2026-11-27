# aura-rs — 开发者说明

面向改代码的人。使用说明看 [仓库根目录的 README](../README.md)。

目标设备：`USB\VID_0B05&PID_19AF`（AURA LED Controller，HID 接口 `MI_02`）。

## 构建

```powershell
cargo build --release --bin aura
# 产物: target\release\aura.exe
```

需要 MSVC 工具链。`.cargo/config.toml` 里开了 `+crt-static`，删掉后 exe 会依赖 `vcruntime140.dll`。

**产物名必须是 `aura.exe`**：`scripts/*.ps1` 里写死的就是这个名字，改名会在运行期直接抛错。

版本号在两处，必须一起改：`Cargo.toml` 的 `version`，以及 `assets/app.rc` 的
`FILEVERSION` / `PRODUCTVERSION`（四段数字）和 `FileVersion` / `ProductVersion`（字符串）。
只改字符串不改四段数字，资源管理器属性页仍显示旧版本。

## 模块

```
main.rs    单 exe 三模式：无参数开界面 / --tray 隐藏窗口 / 其余走 CLI
  ├── cli.rs       命令行与守护进程
  ├── gui.rs       egui 控制台（两页式：主页面 / 设置）
  ├── config.rs    key=value 默认值，GUI、CLI、守护进程共用
  ├── device.rs    控制器模型：握手、分区推导、命令发射
  │     ├── proto.rs  65 字节报文 / 能力表 / 效果枚举
  │     └── hid.rs    SetupAPI 枚举 + WriteFile/ReadFile
  │           └── ffi.rs  Win32 FFI：HID、注册表、自启、互斥体
  ├── fx.rs        软件灯效引擎：22 个动画逐帧生成 RGB
  ├── music.rs     音乐律动：把分析结果渲染成灯帧
  └── audio.rs     WASAPI loopback 采集 + SuperFlux 起音检测
```

## 协议速查

所有报文为 65 字节 HID 输出报告，`buf[0]=0xEC`。

| 报文 | 作用 |
|---|---|
| `EC 82` | 请求固件串（应答 `[1]==0x02`，串在 `[2..18]`） |
| `EC B0` | 请求配置表（应答 `[1]==0x30`，60 字节在 `[4..64]`） |
| `EC 35 ch 00 00 FF` | 把通道切进直连模式，**不发这包直连数据无效**；只在进入时发一次，逐帧重发会频闪 |
| `EC 40 ch off cnt RGB…` | 直连逐 LED，末包 `ch\|=0x80`，每包 ≤20 颗 |
| `EC 35 ch 00 00 mode` | 效果选择 |
| `EC 36 hi lo 00 R G B` | 效果配色，**通道掩码恒为 `0x0001`**，不要跟着灯珠数放大 |
| `EC 3F 55` | 提交，真正生效 |
| `EC 52 53 00 01` | 初始化 |

配置表偏移：`0x02` ARGB 通道数、`0x1B` 板载 LED 数、`0x1D` 12V RGB 接口数。

> 能力表里的 ARGB 通道数是固件上限，不等于实际布线。本机 PRIME B650M-K 报 3 路、
> 实际只接了 zone 2。用 `aura walk` 逐颗点亮、`aura blink` 逐路确认后 `aura use` 记住。
>
> 经 hub 接多把风扇时，若 `walk` 发现只有前 8 颗响应，说明该路实际长度就是 8，
> 且 hub 是**广播**式（每把风扇显示同一段图案，无法单独寻址某一把）。

完整逆向记录见 [../REPORT.md](../REPORT.md)。

## 灯效

两层，共 42 个名称。

**软件动画（22 个，逐帧推流）** — `names()` 里的顺序就是侧栏顺序：

| 名称 | 效果 | 双色 |
|---|---|---|
| `static` | 常量 | |
| `breathing` | 呼吸 | |
| `pulse` | 脉冲（光块沿条行进） | |
| `heartbeat` | 心跳（双跳） | |
| `breathe-gradient` | 渐变呼吸 | ✓ |
| `candle` | 烛光（暖色抖动） | |
| `zipper` | 拉链 | ✓ |
| `orbit` | 环绕 | ✓ |
| `breathe-dual` | 双呼吸（隔颗交替） | ✓ |
| `stack` | 堆叠（填满回落） | ✓ |
| `chase` | 追逐 | |
| `bounce` | 弹跳（彗星来回） | |
| `radar` | 扫描（高斯光带扫过） | |
| `meter` | 电平（填满后回落） | |
| `collide` | 对冲（两端相撞混色） | ✓ |
| `dual` | 双色（互差 180°） | ✓ |
| `comet` | 彗星 | ✓ |
| `sparkle` | 星火（确定性随机闪） | |
| `wave` | 海浪（行进正弦 + 色相偏移） | ✓ |
| `aurora` | 极光（四套固定配色，不跟主副色） | |
| `rainbow` | 色环 | |
| `spectrum-cycle` | 色轮 | |

**固件效果（20 个，控制器内执行，只发一条 `EC 35` 命令）**

`off` `static` `breathing` `flashing` `spectrum-cycle` `rainbow` `rainbow-breathing`
`chase-fade` `spectrum-cycle-chase-fade` `chase` `spectrum-cycle-chase` `wave`
`rainbow-pulse` `random-flicker` `music` `gentle-transition` `wave-propagation`
`wave-propagation-pause` `red-pulse` `direct`

命令行里固件效果加 `fw:` 前缀，音乐加 `music:`：

```powershell
aura anim fw:wave               # 固件里的波浪
aura anim aurora                # 软件动画
aura anim music:music-spectrum  # 音乐律动
aura effects                    # 列出全部
```

## 谁在推帧

灯带**不能**由界面循环驱动：Windows 不给最小化或隐藏的窗口投递重绘，实测帧率会从 116 fps 掉到 9 fps，音乐律动就像卡住一样。

现在的分工：

```
进程启动   start_stream()  推帧线程打开控制器后待命（设备允许多个句柄）
窗口可见   开关关闭         界面自己写帧
窗口隐藏   开关打开         线程立刻接管，设备不用重开
```

关键是**不释放句柄**。释放再重开会触发固件回到默认状态（灯带闪一下白），并且要重新读能力表、重发直连握手，实测有 1–5 秒空档。翻开关只花一帧。

## 音乐律动

`audio.rs` 在采集线程里完成全部信号处理，`music.rs` 只负责把结果画成灯帧。

- **采集**：WASAPI loopback。要用 Render 设备上的 client，却以 `Direction::Capture` 初始化，
  写成 Render 会被拒 `AUDCLNT_EASY90003`（`AUDCLNT_E_WRONG_ENDPOINT_TYPE`）；格式固定成
  32 位 float / 48 kHz / 双声道并开 autoconvert。
- **分析**：1024 点窗先乘 Hann 窗再做 512 段对数 Goertzel（40 Hz–12 kHz）。
  矩形窗的泄漏会让每个频段帧间乱跳，下游怎么平滑都只是在抄抖动。
  为省 CPU，每两个窗才分析一次。
- **起音**：SuperFlux（对数压缩 + 频率方向最大值滤波 + 自适应门限），按窗率在采集线程里算。
  界面只监听一个自增计数器 `onset_seq`，一帧最多响应一次——放到界面循环里算会重复计数或漏计。
- **门限**：`均值 × 倍数 + 地板`，两个参数由 GUI 的滑块通过原子量写入。

## 自启与流所有权

两级，互不排斥：

| 方式 | 触发 | 身份 | 权限 |
|---|---|---|---|
| 注册表 Run 键 | 登录后 | 当前用户 | 无 |
| 计划任务 `ONSTART` | 开机，不等登录 | SYSTEM | 管理员 |

要点：

- Run 键必须从 **HKCU** 读。`registry_string` 默认读 HKLM，用错酒库会让这一级永远误判失败，
  静默跌回慢 28 秒的启动文件夹。
- 登录级走 `wscript` + `.vbs`（GUI 子系统，无控制台窗口），脚本放 `LOCALAPPDATA` 而不是启动文件夹。
- 开机任务跑 `daemon --config <用户配置>`：SYSTEM 身份下 `LOCALAPPDATA` 不是用户的，
  必须显式传路径；日志也跟着配置目录走。
- 两个进程用 `Global\aura-rs-stream` 互斥体协调：守护进程持有，界面每 2 秒检查，
  被占用就不推帧。**互斥体必须带 Everyone 的 DACL**，否则普通用户打不开、界面会误判。
- GUI 在音乐模式下无论谁持有都推帧——session 0 抓不到用户的声音。

打包后要用 `icacls /setintegritylevel Medium`，低完整性下写 AppData / HKCU / 计划任务全是 `os error 5`。

## 配置

`%LOCALAPPDATA%\aura-rs\defaults.txt`，纯文本 `key=value`，18 个键。
查找顺序：`AURA_CONFIG` → `LOCALAPPDATA` → exe 目录 → 当前目录，命中第一个就停。

新增键必须同时改 `load` 与 `save` 两处 `format!`，以及 GUI 的 `persist`，漏一处就静默丢值。

## 与厂商服务共存

`LightingService` 会周期性重放自己的 profile，覆盖手动设置。要稳定控制：

```powershell
Stop-Service LightingService      # 需要管理员
# ... 使用 aura ...
Start-Service LightingService
```

或者直接用 `scripts/install-daemon.ps1` 让它彻底接管（可逆，卸载脚本负责还原）。

## 界面设计

遵循 unslop 流程（unslop by Damir Sokolovsky, @heydamir, CC BY 4.0）。
