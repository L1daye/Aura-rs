# Aura-rs

![aura-rs](docs/banner.png)

ASUS Aura 灯控的 Rust 重实现。直接跟主板上的 Aura HID 控制器
（`USB\VID_0B05&PID_19AF`）通信，不依赖任何 ASUS 组件，也不需要
`LightingService` 在运行。

- 逆向记录：[REPORT.md](REPORT.md)
- 使用说明：[aura-rs/README.md](aura-rs/README.md)

## 它做什么

单文件 `aura.exe`：双击打开控制台，带参数就是命令行工具。

```
灯效        23 个软件动画 + 8 个固件内置效果
调色盘      HSV 画布、色相条、RGB/HSV 通道滑杆、十六进制、常用色
双色        双色/对冲/海浪/极光/彗星/渐变呼吸支持主色 + 副色
调节        饱和度 / 明度 / 速度（0.1x–4x）
主题        4 套莫奈调色
帧率        60 / 120 两档
托盘        关闭时可选收进托盘，支持记住选择
语言        中文 / English
```

## 快速开始

```powershell
cargo build --release --bin aura   # 产物在 aura-rs/target/release/aura.exe
.\aura.exe info                    # 固件、能力表、分区
.\aura.exe walk --leds 30          # 逐颗点亮，确认真实灯带长度
.\aura.exe static ff6600
.\aura.exe demo bounce --secs 20
```

厂商服务会周期性重放它自己的配置，覆盖手动设置；要稳定控制先
`Stop-Service LightingService`，或用 `aura-rs/scripts/install-daemon.ps1`
让 aura 接管。

## 协议要点

所有报文为 65 字节 HID 输出报告，`buf[0] = 0xEC`。

| 报文 | 作用 |
|---|---|
| `EC 82` / `EC B0` | 取固件串 / 取能力表 |
| `EC 35 ch 00 00 FF` | 该通道切进直连模式（不发这包，后续数据被忽略） |
| `EC 40 ch off cnt RGB…` | 直连逐 LED，每包 ≤20 颗，末包 `ch\|=0x80` |
| `EC 3F 55` | 提交，唯一真正生效的一包 |

完整推导过程与实测结论见 [REPORT.md](REPORT.md)。

## 结构

```
aura-rs/src/
  ffi.rs     Win32 FFI：SetupAPI / HID / 注册表 / 自启
  hid.rs     设备枚举与 65 字节报告读写
  proto.rs   报文层：帧、命令码、能力表、固件效果枚举
  device.rs  控制器模型：握手、分区推导、命令发射
  fx.rs      软件灯效引擎（23 个动画 + 全局修饰）
  gui.rs     egui 控制台
  cli.rs     命令行与守护进程
  config.rs  三方共用的默认值
tools/       逆向工具：PE 解析、字符串提取、Ghidra 脚本、图标生成
```

## 已知限制

- 固件效果原有 20 个，实测只有 8 个在这块板子的固件上生效，其余已移除；
  固件效果不支持调速（逆向出的 `0x35` 命令没有速度字段）。
- 能力表里的通道数是控制器上限，不等于主板实际布线，必须用
  `aura walk` 实测。
- 经广播式 ARGB 集线器时，每把风扇显示同一段图案，无法单独寻址某一把。

界面设计遵循 [unslop](https://x.com/heydamir)（by Damir Sokolovsky, CC BY 4.0）。
