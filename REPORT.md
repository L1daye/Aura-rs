# ASUS Aura Lighting Control 1.07.84 — 逆向与 Rust 重写

目标：`D:\download\Lighting_Control_1.07.84_v2\`（ASUS Aura Sync 安装包）
本机环境：ASUS PRIME B650M-K / BIOS 3842 / Windows，Aura 组件已安装并运行

---

## 1. 结论摘要

这套软件不是单体程序，而是 **五层结构**，真正的控制边界在下面两层：

| 层 | 组件 | 传输 | 是否重写 |
|---|---|---|---|
| 安装器 | `Setup.exe` + `data1/2.cab` (InstallShield 6, `ISc(`) | — | 否 |
| 应用界面 | `AuraSetup.exe`（解包自 data2.cab）、`AuraLayerManager.dll` | — | 否 |
| 应用↔服务 | `AuraSdk_x64.dll`（COM）+ 共享内存 `Global\AURASDK` + 互斥体 `Global\AuraSdkTokenMutex` | 共享内存 | 否（已定位，未展开布局） |
| 服务 | `LightingService.exe`（native x86，3.19 MB，log4cxx + libcurl） | COM 调 HAL；HID 写控制器 | 部分 |
| 设备 HAL | `Aac3572MbHal_x86.exe` 等 24 个 COM 进程 + `\\.\GLCKIO2` 内核驱动 | WinUSB / HID / SMBus | 是（协议层） |

**核心可复刻边界**：主板 Aura 控制器 `USB\VID_0B05&PID_19AF`（HID 接口 `MI_02`，usage page `FF72:00A1`，输入/输出报告均为 65 字节）。
Rust 重写直接说这层协议，**不需要装上任何 ASUS 组件、不需要服务在跑**。

---

## 2. 安装包解包

`data1.cab` / `data2.cab` 头为 `49 53 63 28` = `ISc(`，InstallShield 6 私有 CAB。
7-Zip 24.09 的 `cab`/`iscab` 处理器均拒绝，需 `i6comp`/`unshield`。
本机已安装组件完整（`C:\Program Files (x86)\LightingService`、`C:\Program Files\ASUS\Aac*`），
因此**直接对已安装产物做逆向**，比解包安装器更省时且拿到的是运行时真身。

安装参数（`AsusSetup.ini`）：`Version=1.07.84`，静默安装 `AuraSetup.exe -s -f2c:\AURA.log`，
ProductGUID `5899CD4F-8764-4303-A0D9-C60A62CFC24F`。

---

## 3. 服务层逆向

### 3.1 二进制事实

```
LightingService.exe  x86 PE32  MSVC  时间戳 1612421133 (2021-02-04)
导入：POWRPROF / SETUPAPI / AVRT / WINMM / WTSAPI32 / USERENV / KERNEL32 / USER32 /
      GDI32 / ADVAPI32 / ole32 / OLEAUT32 / WS2_32 / SHLWAPI / HID.DLL / WLDAP32 / CRYPT32
无 CLR 头 → 纯原生 C++（同目录 Newtonsoft.Json.dll 服务于 Hue/JSON 子系统，非本进程）
```

定位到的关键符号（字符串交叉引用 → 函数）：

- `[AsRogAuraService]` 服务主体，`CMyWindow::WindowProc` 处理 S3/S4 与 Modern Standby 恢复
- `DeviceScanner::CreateHal` / `DoCreateHal` — 按 CLSID 拉起 HAL COM 进程，超时 20000 ms
- `AuraControllerHelp` — 设备能力聚合（LED / 效果 / EC-only 效果）
- `AacAddressableHal` / `AACAddressableStrip` — ARGB 通道逻辑（静态编入主程序）
- `HueController` — 飞利浦 Hue（libcurl）
- `GA401EffectExecuter` — 笔记本 A 面 LED 矩阵，内嵌 **Lua 脚本引擎**跑灯效
- `\\.\GLCKIO2` — ASUS GLCK 内核驱动句柄，SMBus 直控路径
- `http://127.0.0.1:1042/ArmourySDK?timestamp=...` — 向 Armoury Crate SDK 回调上报（`multipart/form-data`）

### 3.2 状态模型：`LastProfile.xml`

服务把完整灯光状态持久化在 `C:\Program Files (x86)\LightingService\LastProfile.xml`，
这是理解整个软件语义最直接的一份规格：

```xml
<root>
  <header>ASUS_AURA</header><version>1.2</version>
  <funcid>4</funcid>                                   <!-- 全局效果 id -->
  <connecteddevice key="Mainboard_Master">0</connecteddevice>
  <connecteddevice key="AddressableStrip">8</connecteddevice>
  <device key="Group">
    <scene key="S0">
      <mode key="1">
        <led key="0">
          <DeviceName>MotherBoard</DeviceName>
          <type>65536</type>                           <!-- 0x10000 板载 -->
          <color>5789851</color>                       <!-- 0x58589B，24 位整数 -->
          <hue>0.0</hue><saturation>0.2757</saturation><lightness>0.4764</lightness>
          <speed>0</speed><direction>0</direction>
        </led>
        <led key="1"> ... <type>69632</type> ... </led>  <!-- 0x11000 ARGB -->
      </mode>
    </scene>
    <scene key="Non-S0"> <mode key="5"> ... </mode> </scene>   <!-- 关机/待机场景 -->
  </device>
  <device key="HUE"><last_ip></last_ip></device>
  <strip_rgb_adjust><srtip_led><order key="R">0</order><order key="B">1</order><order key="G">2</order></srtip_led></strip_rgb_adjust>
  <addressable_strip_using>1
    <addressable_strip_generation_type key="0">1</addressable_strip_generation_type>
    <addressable_strip_led_count key="0">120</addressable_strip_led_count>
    ...
  </addressable_strip_using>
</root>
```

要点：

- **两套场景**：`S0`（开机运行）与 `Non-S0`（关机/睡眠），各带独立效果
- **设备类型码**：`0x10000` = 板载，`0x11000` = 可寻址灯带
- **颜色是 24 位整数**，按 `R=0,B=1,G=2` 通道重排（见 `strip_rgb_adjust`）
- **ARGB 灯带长度是用户配置项**（默认 120），固件不自动探测

### 3.3 HAL 层与协议证据

`Aac3572MbHal_x86.exe` 导入 `WINUSB.DLL`（仅 5 个函数：`Initialize/Free/QueryInterfaceSettings/QueryPipe/WritePipe`）
与 `HID.DLL`（`GetAttributes/GetHidGuid`），说明它同时具备 WinUSB 与 HID 两条通道。

用 Ghidra 12.1.4 headless 全量反编译（4571 个函数，`out/mbhal_full.c`），
在 RTTI 类 `MyAacLedDevice_L_STRIP_Aura50` / `MyAacLedDevice_ADDR_STRIP_Aura50` 中定位到发包函数：

```c
local_65 = 0x55;
WaitForSingleObject(mutex /* Global\asusaurausb */, INFINITE);
_memset(&local_64, 0, 0x41);      // 65 字节清零
local_64 = 0x3fec;                // 字节: EC 3F
local_62 = local_65;              // 字节: 55
transport->vtbl[1](&local_64, 0x41);
ReleaseMutex(mutex);
```

即 **`EC 3F 55`（65 字节报告）= commit**。这条静态证据与下面第 5 节的协议表完全吻合，
证明本机走的是"主板 Aura 控制器"命令族，且 `Aura50` 就是这个控制器的固件代号。

---

## 4. 设备拓扑（本机实测）

```
USB\VID_0B05&PID_19AF\9876543210           USB Composite Device   (usbccgp)
├─ MI_00  AURA LED Controller               winusb.inf / WINUSB   (未使用)
└─ MI_02  符合 HID 标准的供应商定义设备      input.inf   / HidUsb  ← 实际控制通道
           usage page FF72, usage 00A1, in=65, out=65
```

`AURA LED Controller` 的 `MI_00` 虽被声明为 WinUSB，但服务并未使用它：
`LightingService.exe` 只导入 HID 读侧函数（`HidD_GetPreparsedData/GetHidGuid/GetAttributes/HidP_GetCaps`），
写数据走 `WriteFile` 到 HID 句柄。因此 DLL 劫持 WinUSB 抓不到流量——这条已实测排除。

---

## 5. 协议规格（0B05:19AF 主板控制器）

**帧格式**：固定 65 字节 HID 输出报告，`buf[0] = 0xEC`（报告 ID），其余按命令填充。
读取走中断 IN 端点，同样 65 字节。

### 5.1 查询

| 请求 | 报文 | 应答 |
|---|---|---|
| 固件版本 | `EC 82` | `buf[1]==0x02`，字符串在 `buf[2..18]` |
| 配置表 | `EC B0` | `buf[1]==0x30`，60 字节在 `buf[4..64]` |

配置表布局（实测本机，`AULA3-AR32-0309`）：

| 偏移 | 含义 | 本机值 |
|---|---|---|
| `0x02` | ARGB 通道数 | `03` |
| `0x1B` | 板载 LED 数 | `01` |
| `0x1D` | 12V RGB 接口数 | `02` |
| `0x00` | 版本/表长 | `1E 9F` |

### 5.2 控制

| 命令 | 报文 | 说明 |
|---|---|---|
| 进入直连模式 | `EC 35 <effect_ch> 00 00 FF` | **必须**。不发这包，后续 `0x40` 直连数据被固件静默忽略 |
| 直连（逐 LED） | `EC 40 <cmd> <offset> <count> <R G B ×count>` | `cmd` = 通道号；最后一包 `cmd \|= 0x80`；LED 数 >255 时 `cmd \|= 0x10`，offset 回绕 |
| 效果选择 | `EC 35 <effect_ch> 00 00 <mode>` | `mode` 见下表 |
| 效果配色 | `EC 36 <mask_hi> <mask_lo> 00 <R G B>` | mask = 该通道 LED 位图 |
| **提交** | `EC 3F 55` | **只有这一包会让灯真的变** |
| 初始化 | `EC 52 53 00 01` | 厂商 HAL 在 init 时发一次 |

分包：每包最多 `LEDS_PER_PACKET = 20` 个 LED（`(65-5)/3`）。

### 5.3 效果 id

```
00 Off            01 Static          02 Breathing        03 Flashing
04 SpectrumCycle  05 Rainbow         06 RainbowBreath    07 ChaseFade
08 SpectrumChaseFade  09 Chase       0A SpectrumChase    0B Wave
0C RainbowPulse   0D RandomFlicker   0E Music            10 GentleTransition
11 WavePropagation 12 WavePropagationPause 13 RedPulse    FF Direct
```

### 5.4 通道编号规则

- 固件名以 `AULA3-AR32` 开头（本机即是）→ ARGB 效果通道 **从 0 开始**
- 否则 ARGB 通道从 1 开始，板载占用通道 0
- 直连模式板载通道固定为 `0x04`，ARGB 通道为 `0..n-1`

### 5.5 本机实测分区映射（重要）

能力表报 3 个 ARGB 通道，但 PRIME B650M-K 只焊了**一路**。逐通道闪烁实测：

| zone | 通道 | 结果 |
|---|---|---|
| 0 | 板载 `0x04` | 无反应（该板无独立可寻址板载灯珠） |
| 1 | ARGB 0 | 无反应 |
| **2** | **ARGB 1** | **点亮，就是机箱那条灯带** |
| 3 | ARGB 2 | 无反应 |

即：**能力表是控制器固件的能力上限，不是主板实际布线**。任何按 `config_table` 直接推算灯带数量的实现都会在此类板卡上错位，
必须做物理通道探测。本工程把探测结果持久化为默认分区（`aura-rs use 2 --leds N`）。

同类陷阱还有 `0x1B`（板载 LED 数）= 1 但实际不可寻址，以及 `0x1D`（12V RGB 接口）= 2 而板上只有 2 个确实存在的 RGB 接口——
两者都不能直接当成"可用 zone"。

### 5.6 灯带长度与 hub 拓扑（实测补充）

该 ARGB 接口经集线器接多把风扇。用逐颗点亮的探测（`aura-rs walk --leds 30`）实测：

- **只有 LED 0–7 有响应**，8 往后无任何反应 → 实际可寻址长度是 **8 颗**，不是固件/配置里写的 120
- 8 个位置在**所有风扇上同步**移动 → hub 把 ARGB 数据**广播**到各端口而非级联

推论：这类接法下无法单独寻址某一颗风扇，只能在"每把扇子内部 8 颗"这个公共坐标系上做图案。
需要独立控制每把风扇，只能换级联型 hub 或直接接到灯带（非广播分线）。

先前"所有风扇同一个颜色在循环"的现象，正是因为按 30 颗发送时只有前 8 颗被硬件消费，
其余数据被丢弃，视觉上退化成一段会转动的窄渐变。

---

## 6. Rust 重写

工程：`aura-rs/`（无第三方依赖，除 CLI 用 clap）

| 文件 | 职责 |
|---|---|
| `src/ffi.rs` | SetupAPI / HID / kernel32 手写 FFI 声明（ABI 显式，不依赖 windows crate 版本） |
| `src/hid.rs` | HID 设备枚举（`SetupDiGetClassDevs` → 接口路径 → `CreateFile` → `HidP_GetCaps`）、65 字节报告读写 |
| `src/proto.rs` | 报文构造器、能力表解析、固件串解析、效果枚举 |
| `src/device.rs` | 控制器模型：初始化握手、分区推导、直连/效果/提交命令发射、HSV 色彩工具 |
| `src/fx.rs` | 软件灯效引擎（静态/呼吸/彩虹/色轮/追逐/彗星/脉冲），逐帧生成 LED 缓冲 |
| `src/main.rs` | CLI：`list / info / firmware / static / direct / effect / off / demo / effects` |

对应关系：`proto.rs` ↔ 厂商 `AsusAuraUSBController`；`fx.rs` ↔ 服务内 `GA401EffectExecuter` 的动画层；
`device.rs` ↔ `DeviceScanner` + `AuraControllerHelp`；`LastProfile.xml` 的场景/通道语义由 CLI 参数直接表达。

### 用法

```powershell
aura-rs list                                  # 枚举 0B05:* 控制器
aura-rs info                                  # 固件 + 能力表 + 分区
aura-rs static ff0000 --zone 1 --leds 30      # ARGB 1 号口 30 颗全红
aura-rs effect rainbow --zone 1               # 固件内置彩虹
aura-rs demo comet --zone 1 --leds 30 --secs 10
aura-rs off
```

### 实测输出（本机，服务已停止）

```
firmware    : AULA3-AR32-0309
report size : out=65 in=65
capabilities: mainboard LEDs 1 / RGB headers 2 / ARGB headers 3
zones: [0] Mainboard(1 LED)  [1..3] Addressable header 1..3
```

---

## 7. 实验记录与排除项

1. **7-Zip 无法解 `ISc(` CAB** → 改走已安装产物，避免引入 i6comp。
2. **Ghidra headless 首次失败**：`Path element starting with '.' is not permitted`，
   因为 craft-anything 把工程目录放在 `.dsh` 下。绕过：直接用自带 Ghidra，工程落在 `E:\test\aura-re\ghproj`。
3. **WinUSB 代理抓包失败**：写了 Rust x86 代理 DLL（`winusb-proxy/`，转发 5 个导出并记录报文），
   一度被 HAL 正常加载（模块路径确认），但**零调用**——证明 HAL 不走 WinUSB 控制这颗控制器。
4. **结论**：控制器在 HID `MI_02` 上，`0xEC` 报告族成立，静态反编译证据与协议表一致，
   无需再做流量抓包。

---

## 8. 未完成 / 后续可做

- `Global\AURASDK` 共享内存布局（应用↔服务）未展开，展开后可让第三方程序复用厂商服务的
  效果引擎与多设备同步（Hue、外设、AIO）。
- 12V RGB 接口（2 个）与板载灯珠的独立寻址：当前按固件能力表统一走通道 0，
  多接口板卡需要按 `0x1B/0x1D` 推导 `start_led` 偏移后再分包。
- 音乐律动（`Aura` 的 Music 效果依赖服务侧捕获音频）在 Rust 侧只留了接口，未接 WASAPI 环回。
- 关机场景（`Non-S0`）需要注册服务级电源事件，CLI 版未实现。
