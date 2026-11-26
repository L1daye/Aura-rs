p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "    autostart: bool,\n    board: String,"
assert old in s
s = s.replace(old, "    autostart: bool,\n    autostart_failed: bool,\n    board: String,", 1)
old2 = "            autostart: crate::ffi::autostart_enabled(),"
assert old2 in s
s = s.replace(old2, "            autostart: crate::ffi::autostart_enabled(),\n            autostart_failed: false,", 1)
old3 = """                if ui
                    .checkbox(&mut auto, "开机自启（登录后在后台运行守护进程）")
                    .changed()
                {
                    if crate::ffi::set_autostart(auto) {
                        self.autostart = auto;
                    }
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "只负责登录后拉起守护进程；LightingService 需要单独停用（见 scripts）。",
                    )
                    .size(11.0)
                    .color(MUTED),
                );"""
assert old3 in s
s = s.replace(old3, """                if ui
                    .checkbox(&mut auto, "开机自启（登录后在后台运行守护进程）")
                    .changed()
                {
                    let ok = crate::ffi::set_autostart(auto);
                    self.autostart = crate::ffi::autostart_enabled();
                    self.autostart_failed = !ok;
                }
                ui.add_space(4.0);
                if self.autostart_failed {
                    ui.label(
                        RichText::new("写入失败：当前环境不允许创建计划任务，请以管理员运行 scripts\\\\install-daemon.ps1")
                            .size(11.0)
                            .color(Color32::from_rgb(0xe5, 0x48, 0x4d)),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            "只负责登录后拉起守护进程；LightingService 需要单独停用（见 scripts）。",
                        )
                        .size(11.0)
                        .color(MUTED),
                    );
                }""", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
