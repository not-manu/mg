use ratatui::style::Color;

use crate::git::Kind;

const fn hex(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const TX: Color = hex(0xCECDC3);
pub const TX2: Color = hex(0x878580);
pub const TX3: Color = hex(0x575653);
pub const GREY: Color = hex(0x6F6E69);
pub const UI: Color = hex(0x282726);
pub const UI_FAINT: Color = hex(0x1C1B1A);
pub const BLUE: Color = hex(0x4385BE);
pub const GREEN: Color = hex(0x879A39);
pub const YELLOW: Color = hex(0xD0A215);
pub const RED: Color = hex(0xD14D41);
pub const ORANGE: Color = hex(0xDA702C);
pub const ADD_BG: Color = hex(0x1A1E0C);
pub const DEL_BG: Color = hex(0x261312);

pub fn kind(kind: Kind) -> Color {
    match kind {
        Kind::Added | Kind::Untracked => GREEN,
        Kind::Modified => YELLOW,
        Kind::Deleted | Kind::Conflict => RED,
        Kind::TypeChange => ORANGE,
    }
}

fn group(name: &str) -> Option<u32> {
    Some(match name {
        "rust" => 0xD34516,
        "cloudflare" => 0xFF5F08,
        "react" => 0x58C4DC,
        "typescript" => 0x3178C6,
        "javascript" => 0xF7DF1E,
        "python" => 0x5A9FD4,
        "go" => 0x00ACD7,
        "lua" => 0x6F6FE0,
        "css" => 0x9966CC,
        "html" => 0xE44D26,
        "astro" => 0xF041FF,
        "svelte" => 0xFF3E00,
        "vue" => 0x42B883,
        "bash" => 0x4DA825,
        "zig" => 0xF7A41D,
        "swift" => 0xF05138,
        "kotlin" => 0x7F52FF,
        "ruby" => 0xCC342D,
        "nix" => 0x7EBAE4,
        "cpp" => 0x659AD2,
        "latex" => 0x008080,
        "glsl" => 0x5586A4,
        "docker" => 0x6172FF,
        "data" => 0xCE5D97,
        "sql" => 0x3AA99F,
        "text" => 0x878580,
        "markdown" => 0xA699D0,
        "dim" => 0x575653,
        "image" => 0xDA702C,
        "document" => 0x8B7EC8,
        "media" => 0x5ABDAC,
        _ => return None,
    })
}

fn by_ext(ext: &str) -> &'static str {
    match ext {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" | "jsx" => "react",
        "js" | "mjs" | "cjs" => "javascript",
        "py" | "pyi" => "python",
        "go" => "go",
        "lua" => "lua",
        "css" | "scss" => "css",
        "html" => "html",
        "astro" => "astro",
        "svelte" => "svelte",
        "vue" => "vue",
        "sh" | "bash" | "zsh" => "bash",
        "zig" => "zig",
        "swift" => "swift",
        "kt" | "kts" => "kotlin",
        "rb" => "ruby",
        "nix" => "nix",
        "cpp" | "cc" | "hpp" => "cpp",
        "tex" | "sty" | "cls" => "latex",
        "glsl" | "vert" | "frag" => "glsl",
        "json" | "jsonc" | "toml" | "yaml" | "yml" | "csv" | "tsv" => "data",
        "md" | "mdx" => "markdown",
        "txt" | "ttf" | "otf" | "woff" | "woff2" => "text",
        "lock" | "zip" | "tar" | "gz" | "tgz" | "xz" | "7z" | "dmg" => "dim",
        "sql" => "sql",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "ico" | "bmp" | "tiff" | "heic" | "svg" | "aseprite"
        | "ase" | "psd" | "fig" | "blend" => "image",
        "pdf" | "docx" | "pptx" | "xlsx" | "epub" => "document",
        "mp4" | "mov" | "mkv" | "webm" | "mp3" | "wav" | "flac" | "ogg" | "m4a" => "media",
        _ => "",
    }
}

fn by_name(name: &str) -> Option<&'static str> {
    match name {
        "wrangler.jsonc" | "wrangler.json" | "wrangler.toml" | "worker-configuration.d.ts" => Some("cloudflare"),
        "Dockerfile" => Some("docker"),
        _ => None,
    }
}

pub fn ext_span(name: &str) -> Option<(usize, Color)> {
    let ext_start = if name.ends_with(".d.ts") && name.len() > 5 {
        Some(name.len() - 5)
    } else {
        name.rfind('.').filter(|&i| i > 0)
    };
    let key = by_name(name)
        .or_else(|| ext_start.map(|i| by_ext(name[i..].rsplit('.').next().unwrap_or_default())).filter(|k| !k.is_empty()))
        .or_else(|| name.starts_with('.').then_some("text"))?;
    Some((ext_start.unwrap_or(0), hex(group(key)?)))
}
