use std::{env, fs, path::PathBuf};

fn main() {
    let theme = env::var("DEP_OXIDT_UI_THEME").unwrap();
    let cards = env::var("DEP_OXIDT_GENUI_SOURCE").unwrap();
    let input = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("input.css");
    for path in [&theme, &cards] {
        println!("cargo::rerun-if-changed={path}");
    }
    fs::write(
        &input,
        format!(
            r#"@import "tailwindcss" source(none);
@import "{theme}/oxidt.css";
@source "{cards}/**/*.rs";"#
        ),
    )
    .unwrap();
    topcoat_tailwind::BuildConfig::new()
        .input(input)
        .render()
        .unwrap();
}
