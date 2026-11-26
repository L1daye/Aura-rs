"""Patch cli.rs: accept `fw:` effect names in `anim`, and teach the daemon
to apply a firmware effect once instead of streaming frames."""

import re
import sys

path = r"src\cli.rs"
src = open(path, "r", encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub_once(pattern, repl, label, flags=re.S):
    global src
    new, n = re.subn(pattern, repl, src, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    src = new
    print(f"ok   {label}")


# 1) validation accepts firmware effects
sub_once(
    r"""                if Animation::parse\(&n, Rgb::new\(255, 255, 255\)\)\.is_none\(\) \{
                    return Err\(format!\("unknown animation '\{n\}' \(try `aura-rs effects`\)"\)\);
                \}""",
    """                if !valid_effect_name(&n) {
                    return Err(format!("unknown effect '{n}' (try `aura effects`)"));
                }""",
    "anim validation",
)

# 2) helper
sub_once(
    r"fn find_controller\(pid: Option<&str>\) -> Result<AuraController, String> \{",
    """/// Software animation name, or `fw:<name>` for a controller-side effect.
fn valid_effect_name(name: &str) -> bool {
    match name.strip_prefix("fw:") {
        Some(rest) => Effect::from_name(rest).is_some(),
        None => Animation::parse(name, Rgb::new(255, 255, 255)).is_some(),
    }
}

fn find_controller(pid: Option<&str>) -> Result<AuraController, String> {""",
    "valid_effect_name",
)

# 3) daemon state
sub_once(
    r"    let mut anim = Animation::Off;\n    let mut color = Rgb::new\(255, 255, 255\);",
    """    let mut anim = Animation::Off;
    let mut fw_effect: Option<Effect> = None;
    let mut fw_applied = false;
    let mut color = Rgb::new(255, 255, 255);""",
    "daemon state",
)

# 4) reload branch handles fw:
sub_once(
    r"""            let wanted = d\.anim\.unwrap_or_else\(\|\| "off"\.into\(\)\);
            if wanted != anim_name \{
                anim_name = wanted\.clone\(\);
                anim = Animation::parse\(&anim_name, color\)\.unwrap_or\(Animation::Off\);
                println!\("animation -> \{anim_name\}"\);
            \} else \{
                // Colour may have changed for the same animation\.
                anim = Animation::parse\(&anim_name, color\)\.unwrap_or\(Animation::Off\);
            \}""",
    """            let wanted = d.anim.unwrap_or_else(|| "off".into());
            if wanted != anim_name {
                anim_name = wanted.clone();
                fw_applied = false;
                if let Some(rest) = anim_name.strip_prefix("fw:") {
                    fw_effect = Effect::from_name(rest);
                    anim = Animation::Off;
                } else {
                    fw_effect = None;
                    anim = Animation::parse(&anim_name, color).unwrap_or(Animation::Off);
                }
                println!("effect -> {anim_name}");
            } else if fw_effect.is_none() {
                // Colour may have changed for the same animation.
                anim = Animation::parse(&anim_name, color).unwrap_or(Animation::Off);
            }""",
    "reload branch",
)

# 5) reconnect invalidates the applied firmware effect
sub_once(
    r"""                Err\(e\) => \{
                    eprintln!\("waiting for controller: \{e\}"\);
                    std::thread::sleep\(Duration::from_secs\(2\)\);
                    continue;
                \}""",
    """                Err(e) => {
                    eprintln!("waiting for controller: {e}");
                    fw_applied = false;
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }""",
    "reconnect reset",
)

# 6) apply firmware effect instead of streaming
sub_once(
    r"""        let frame = anim\.frame\(start\.elapsed\(\)\.as_secs_f32\(\), leds\);""",
    """        if let Some(effect) = fw_effect {
            if !fw_applied {
                let ctl_ref = ctl.as_ref().expect("controller present");
                if let Some(z) = ctl_ref.zones.get(zone_idx).cloned() {
                    let _ = ctl_ref.send_effect(&z, effect, color);
                    println!("firmware effect applied on zone {zone_idx}");
                }
                fw_applied = true;
            }
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }

        let frame = anim.frame(start.elapsed().as_secs_f32(), leds);""",
    "daemon apply",
)

open(path, "w", encoding="utf-8", newline="\n").write(src)
print("written")
