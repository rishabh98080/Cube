use std::env;
use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=logo");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let logo_dir = Path::new("logo");

    let mut pngs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(logo_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("png"))
                .unwrap_or(false)
            {
                println!("cargo:rerun-if-changed={}", p.display());
                pngs.push(p);
            }
        }
    }
    pngs.sort();

    let app_logo = logo_dir.join("app_logo.png");
    let chosen_logo = if app_logo.is_file() {
        Some(app_logo)
    } else {
        pngs.first().cloned()
    };

    let app_icon = logo_dir.join("app_icon.png");
    let chosen_icon = if app_icon.is_file() {
        Some(app_icon)
    } else {
        chosen_logo.clone()
    };

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let logo_bytes_expr = match chosen_logo {
        Some(p) => {
            let abs = Path::new(&manifest_dir).join(p);
            format!("include_bytes!(r#\"{}\"#)", abs.display())
        }
        None => "&[]".to_string(),
    };
    let icon_bytes_expr = match chosen_icon {
        Some(p) => {
            let abs = Path::new(&manifest_dir).join(p);
            format!("include_bytes!(r#\"{}\"#)", abs.display())
        }
        None => "&[]".to_string(),
    };

    let poster_gif = logo_dir.join("poster_loader.gif");
    let poster_bytes_expr = if poster_gif.is_file() {
        let abs = Path::new(&manifest_dir).join(&poster_gif);
        format!("include_bytes!(r#\"{}\"#)", abs.display())
    } else {
        "&[]".to_string()
    };

    let generated = format!(
        "const EMBEDDED_APP_LOGO: &[u8] = {};\nconst EMBEDDED_APP_ICON: &[u8] = {};\nconst EMBEDDED_POSTER_GIF: &[u8] = {};\n",
        logo_bytes_expr, icon_bytes_expr, poster_bytes_expr
    );
    fs::write(Path::new(&out_dir).join("embedded_logo.rs"), generated)
        .expect("Failed to write embedded_logo.rs");
}
