import sys
p = r"src\cli.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "    /// List the effect and animation names understood by the CLI.\n    Effects,"
assert old in s
s = s.replace(old, """    /// Inspect or change the per-user autostart entry.
    Autostart {
        /// on | off; omit to print the current state.
        state: Option<String>,
    },
    /// List the effect and animation names understood by the CLI.
    Effects,""", 1)

old2 = "        Cmd::Effects => {"
assert old2 in s
s = s.replace(old2, """        Cmd::Autostart { state } => {
            match state.as_deref() {
                None => println!(
                    "autostart = {}",
                    if crate::ffi::autostart_enabled() { "on" } else { "off" }
                ),
                Some("on") | Some("enable") => {
                    let ok = crate::ffi::set_autostart(true);
                    println!("set on -> {ok}");
                    println!("readback = {}", crate::ffi::autostart_enabled());
                }
                Some("off") | Some("disable") => {
                    let ok = crate::ffi::set_autostart(false);
                    println!("set off -> {ok}");
                    println!("readback = {}", crate::ffi::autostart_enabled());
                }
                Some(other) => return Err(format!("unknown state '{other}' (on|off)")),
            }
            return Ok(());
        }
        Cmd::Effects => {""", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
