# aura-rs

ASUS Aura 主板灯控的 Rust 重实现。直接使用控制器自带的 HID 协议，
不依赖任何 ASUS 组件，也不需要 `LightingService` 运行。

目标设备：`USB\VID_0B05&PID_19AF`（AURA LED Controller，HID 接口 `MI_02`）

## 构建

```powershell
cargo build --release
# 产物: target\release\aura-rs.exe
```

## 命令

```
aura-rs list                                     列出 0B05:* 控制器
aura-rs info                                     固件版本 / 能力表 / 分区布局
aura-rs firmware                                 只读固件串
aura-rs use 2 --leds 30                          记住默认分区与灯带长度
aura-rs static ff0000                            单色填充（走默认分区）
aura-rs direct ff0000,00ff00,0000ff              逐个 LED 指定颜色
aura-rs effect rainbow                           交给固件跑内置效果
aura-rs demo comet --secs 10                     软件动画逐帧推送
aura-rs demo bounce / collide / dual             短灯带专用动画（8 颗效果更好）
aura-rs blink --times 5                          闪一下，用来确认分区对应哪块灯
aura-rs off                                      全灭
aura-rs effects                                  列出全部效果名
```

`--zone` 省略时按 `显式参数 → 保存的默认 → 第一个 ARGB 分区` 依次解析；
默认值存在可执行文件旁的 `aura-rs.defaults.txt`（或 `%LOCALAPPDATA%\aura-rs\defaults.txt`，
可用 `AURA_CONFIG` 环境变量覆盖）。

> **注意**：能力表里的 ARGB 通道数是控制器固件上限，不等于主板实际布线。
> 本机 PRIME B650M-K 报 3 路、实际只接了 zone 2 一路，用 `aura-rs walk --zone N` 逐颗点亮、
> `aura-rs blink --zone N` 逐路确认后再 `use` 记住。
>
> 经 hub 接多把风扇时，若 `walk` 发现只有前 8 颗有响应，说明该路实际长度就是 8，
> 且 hub 是**广播**式（每把风扇显示同一段图案，无法单独寻址某一把扇子）。

`--zone` 取自 `aura-rs info` 的分区编号；ARGB 灯带长度固件不探测，用 `--leds` 指定。

## 与厂商服务共存

`LightingService` 会周期性重放自己的 profile，覆盖手动设置。要稳定控制：

```powershell
Stop-Service LightingService      # 需要管理员
# ... 使用 aura-rs ...
Start-Service LightingService
```

## 架构

```
main.rs   CLI 编排
  ├── device.rs  控制器模型：握手、分区推导、命令发射
  │     ├── proto.rs  65 字节报文 / 能力表 / 效果枚举
  │     └── hid.rs    SetupAPI 枚举 + WriteFile/ReadFile
  │           └── ffi.rs  Win32 FFI 声明
  └── fx.rs      软件灯效引擎（呼吸/彩虹/追逐/彗星/脉冲）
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
| `EC 36 hi lo 00 R G B` | 效果配色 |
| `EC 3F 55` | 提交，真正生效 |
| `EC 52 53 00 01` | 初始化 |

配置表偏移：`0x02` ARGB 通道数、`0x1B` 板载 LED 数、`0x1D` 12V RGB 接口数。

完整逆向记录见 `../REPORT.md`。



## 灯效

两层，共 39 个：

**软件动画（19 个，逐帧推流）**

| 名称 | 效果 |
|---|---|
| `static` | 常量 |
| `breathing` | 呼吸 |
| `pulse` | 脉冲 |
| `heartbeat` | 心跳（双跳） |
| `breathe-gradient` | 渐变呼吸（沿条渐变 + 明暗呼吸） |
| `candle` | 烛光（暖色抖动） |
| `chase` | 追逐 |
| `bounce` | 弹跳（彗星来回） |
| `radar` | 扫描（高斯光带扫过） |
| `meter` | 电平（填满后回落） |
| `collide` | 对冲（两端相撞混色） |
| `dual` | 双色（互差 180°） |
| `comet` | 彗星 |
| `sparkle` | 星火（确定性随机闪） |
| `wave` | 海浪（行进正弦 + 色相偏移） |
| `aurora` | 极光（低饱和多色漂移） |
| `rainbow` | 色环 |
| `spectrum-cycle` | 色轮 |
| `off` | 熄灭 |

**固件效果（20 个，控制器内执行，只发一条 `EC 35` 命令）**

`off` `static` `breathing` `flashing` `spectrum-cycle` `rainbow` `rainbow-breathing`
`chase-fade` `spectrum-cycle-chase-fade` `chase` `spectrum-cycle-chase` `wave`
`rainbow-pulse` `random-flicker` `music` `gentle-transition` `wave-propagation`
`wave-propagation-pause` `red-pulse` `direct`

命令行里固件效果加 `fw:` 前缀：

```powershell
aura anim fw:wave        # 用固件里的波浪
aura anim aurora         # 用软件动画
aura effects             # 列出全部
```

## 图形界面

```powershell
cargo build --release --bin aura-gui
.\target\release\aura-gui.exe
```

左栏选灯效，主区是 8 颗灯的实时预览和调色盘：

- HSV 画布（拖拽取色）+ 竖直色相条
- 当前色块 + 十六进制输入
- **RGB / HSV 两组通道滑杆**，可切换；每条都有 0–255 / 0–359 / 0–100 的数值框，
  可以直接输入精确值，也可以点轨道跳转
- 八个常用色
底部 mono 行回显当前真实发出的 HID 报文。

两种工作方式自动切换：

- 能打开控制器（厂商服务已停、守护进程未运行）→ 自己逐帧驱动，状态显示「直连」
- 设备被占用 → 退化为设置面板，把选择写进 `aura-rs.defaults.txt`，守护进程 2 秒内应用

界面设计遵循 unslop 流程（unslop by Damir Sokolovsky, @heydamir, CC BY 4.0）。

## 守护进程（接管灯光）

本机只有一路 Aura 设备（`0B05:19AF`），`LightingService` 没有别的用途，
因此可以让 aura-rs 常驻并取代它：开机自启、动画持续播放、改动画不需要重启。

```powershell
# 需要管理员
.\scripts\install-daemon.ps1          # 禁用 LightingService + 注册登录自启 + 立即启动

.\target\release\aura-rs.exe anim bounce           # 切换动画（2 秒内生效）
.\target\release\aura-rs.exe anim collide --color ff3300
.\target\release\aura-rs.exe anim                  # 查看当前设置

.\scripts\uninstall-daemon.ps1        # 还原：删任务 + 恢复 LightingService
```

守护进程的行为：

- 每 2 秒重读 `aura-rs.defaults.txt`，动画与颜色热切换
- 写入失败（睡眠唤醒、设备复位、被别的进程抢占）自动重连，不退出
- 重连后会重新做一次 `0x35 … FF` 直连握手，因此唤醒后灯不会卡在旧状态

参数：`aura-rs daemon --fps 60`（默认 30）。



