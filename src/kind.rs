// File-kind split: code renders light gray, shell green, config steel blue,
// text warm paper, binaries dark slate. Content-sniffed binaries win over
// extensions; extension lookup is lowercase, basenames come second.
use crate::model::FileKind;

const CODE_EXTENSIONS: &[&str] = &[
    "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "py", "pyi", "java", "kt", "kts",
    "scala", "groovy", "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "cs", "go", "rs", "swift",
    "dart", "rb", "php", "pl", "pm", "lua", "r", "jl", "ex", "exs", "erl", "hrl", "ml", "mli",
    "hs", "clj", "cljs", "zig", "elm", "purs", "vue", "svelte", "astro", "html", "htm", "css",
    "scss", "sass", "less", "sql", "graphql", "gql", "proto", "tf", "glsl", "vert", "frag", "wgsl",
    "vim", "el",
];
const SHELL_EXTENSIONS: &[&str] = &[
    "sh", "bash", "zsh", "fish", "ksh", "csh", "tcsh", "dash", "ps1", "psm1", "bat", "cmd",
];
const CONFIG_EXTENSIONS: &[&str] = &[
    "json",
    "jsonc",
    "json5",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "config",
    "env",
    "properties",
    "props",
    "xml",
    "xsd",
    "plist",
    "editorconfig",
];
const TEXT_EXTENSIONS: &[&str] = &[
    "md", "mdx", "markdown", "txt", "rst", "adoc", "log", "csv", "tsv",
];
const BINARY_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "svg", "woff", "woff2", "ttf", "otf", "eot",
    "pdf", "zip", "tar", "gz", "7z", "rar", "exe", "dll", "so", "dylib", "a", "o", "class", "jar",
    "war", "mp3", "mp4", "wav", "ogg", "mov", "sqlite", "db", "dat", "bin", "hex",
];
const CODE_BASENAMES: &[&str] = &[
    "dockerfile",
    "makefile",
    "rakefile",
    "gemfile",
    "vagrantfile",
];
const CONFIG_BASENAMES: &[&str] = &[
    ".babelrc",
    ".eslintrc",
    ".prettierrc",
    ".npmrc",
    ".nvmrc",
    ".gitignore",
    ".gitattributes",
    ".dockerignore",
    "cmakelists.txt",
];
const TEXT_BASENAMES: &[&str] = &[
    "license",
    "licence",
    "notice",
    "authors",
    "changelog",
    "readme",
    "copying",
    "contributing",
    "todo",
];

const CODE_ROOF: &str = "#a8adb5";
const CONFIG_ROOF: &str = "#5b8dd9";
const SHELL_ROOF: &str = "#2fa866";
const TEXT_ROOF: &str = "#e8dcc0";
const BINARY_ROOF: &str = "#4e5560";

pub fn file_kind_for_path(path: &str, binary: bool) -> FileKind {
    if binary {
        return FileKind::Binary;
    }
    let lower = path.to_lowercase();
    let basename = lower.rsplit('/').next().unwrap_or(&lower);
    let extension = basename.rfind('.').map(|index| &basename[index + 1..]);
    if extension.is_some_and(|ext| BINARY_EXTENSIONS.contains(&ext)) {
        return FileKind::Binary;
    }
    if CONFIG_BASENAMES.contains(&basename)
        || extension.is_some_and(|ext| CONFIG_EXTENSIONS.contains(&ext))
    {
        return FileKind::Config;
    }
    if extension.is_some_and(|ext| SHELL_EXTENSIONS.contains(&ext)) {
        return FileKind::Shell;
    }
    if CODE_BASENAMES.contains(&basename)
        || extension.is_some_and(|ext| CODE_EXTENSIONS.contains(&ext))
    {
        return FileKind::Code;
    }
    if TEXT_BASENAMES.contains(&basename)
        || extension.is_some_and(|ext| TEXT_EXTENSIONS.contains(&ext))
    {
        return FileKind::Text;
    }
    FileKind::Text
}

pub fn file_style_for(path: &str, binary: bool) -> (FileKind, &'static str) {
    let kind = file_kind_for_path(path, binary);
    let roof = match kind {
        FileKind::Code => CODE_ROOF,
        FileKind::Shell => SHELL_ROOF,
        FileKind::Config => CONFIG_ROOF,
        FileKind::Text => TEXT_ROOF,
        FileKind::Binary => BINARY_ROOF,
    };
    (kind, roof)
}
