//! One manifest model for the alpha CLI.
//!
//! New projects use `laras.toml`. Existing projects keep `laras.mod` during
//! the transition. Both formats parse into `Manifest`; a directory holding
//! both files is a conflict and is rejected instead of silently picking one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::project::ProjErr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestFormat {
    Mod,
    Toml,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    pub profile: String,
    pub target: String,
    pub os: String,
    pub abi: String,
    pub features: String,
    pub opt: String,
    pub root: String,
    pub kind: String,
    pub entry: String,
    pub policy: String,
    pub dep: Vec<(String, String)>,
    pub native: Vec<String>,
    pub caps: Vec<String>,
    pub format: ManifestFormat,
}

pub const MANIFEST_KEYS: &[&str] = &[
    "profile", "target", "os", "abi", "features", "opt", "root", "kind", "entry", "policy", "dep",
    "native", "caps",
];

pub fn manifest_file_name(format: ManifestFormat) -> &'static str {
    match format {
        ManifestFormat::Mod => "laras.mod",
        ManifestFormat::Toml => "laras.toml",
    }
}

fn split_list(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    raw.split(',').map(|s| s.to_string()).collect()
}

impl Manifest {
    fn from_map(map: BTreeMap<String, String>, format: ManifestFormat) -> Result<Self, ProjErr> {
        for &k in MANIFEST_KEYS {
            if !map.contains_key(k) {
                return Err(ProjErr::err("MANIFEST", format!("missing required key '{}'", k)));
            }
        }
        let mut dep = Vec::new();
        for entry in split_list(&map["dep"]) {
            let (name, path) = entry.split_once('=').ok_or_else(|| {
                ProjErr::err("MANIFEST", format!("dependency '{}' must be name=path", entry))
            })?;
            if name.is_empty() || path.is_empty() {
                return Err(ProjErr::err(
                    "MANIFEST",
                    format!("dependency '{}' must be name=path", entry),
                ));
            }
            if dep.iter().any(|(n, _): &(String, String)| n == name) {
                return Err(ProjErr::err(
                    "MANIFEST",
                    format!("duplicate dependency '{}'", name),
                ));
            }
            dep.push((name.to_string(), path.to_string()));
        }
        let native = split_list(&map["native"]);
        let caps = split_list(&map["caps"]);
        crate::project::validate_rel_path(&map["root"], "root")?;
        Ok(Manifest {
            profile: map["profile"].clone(),
            target: map["target"].clone(),
            os: map["os"].clone(),
            abi: map["abi"].clone(),
            features: map["features"].clone(),
            opt: map["opt"].clone(),
            root: map["root"].clone(),
            kind: map["kind"].clone(),
            entry: map["entry"].clone(),
            policy: map["policy"].clone(),
            dep,
            native,
            caps,
            format,
        })
    }

    /// Canonical legacy text of this manifest. The existing profile pipelines
    /// consume it, so both formats share exactly one validation path.
    pub fn to_legacy_text(&self) -> String {
        let dep = self
            .dep
            .iter()
            .map(|(n, p)| format!("{}={}", n, p))
            .collect::<Vec<_>>()
            .join(",");
        let mut s = String::new();
        s.push_str(&format!("profile={}\n", self.profile));
        s.push_str(&format!("target={}\n", self.target));
        s.push_str(&format!("os={}\n", self.os));
        s.push_str(&format!("abi={}\n", self.abi));
        s.push_str(&format!("features={}\n", self.features));
        s.push_str(&format!("opt={}\n", self.opt));
        s.push_str(&format!("root={}\n", self.root));
        s.push_str(&format!("kind={}\n", self.kind));
        s.push_str(&format!("entry={}\n", self.entry));
        s.push_str(&format!("policy={}\n", self.policy));
        s.push_str(&format!("dep={}\n", dep));
        s.push_str(&format!("native={}\n", self.native.join(",")));
        s.push_str(&format!("caps={}\n", self.caps.join(",")));
        s
    }
}

pub fn parse_mod_text(text: &str) -> Result<Manifest, ProjErr> {
    if text.contains('\r') {
        return Err(ProjErr::err("MANIFEST", "CRLF line endings forbidden in laras.mod"));
    }
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let total_lines = text.split('\n').count();
    for (idx, line) in text.split('\n').enumerate() {
        if line.is_empty() {
            if idx + 1 == total_lines {
                continue;
            }
            return Err(ProjErr::err("MANIFEST", format!("blank line at {}", idx + 1)));
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("missing '=' at line {}", idx + 1)))?;
        if !MANIFEST_KEYS.contains(&k) {
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in laras.mod", k)));
        }
        if map.insert(k.to_string(), v.to_string()).is_some() {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in laras.mod", k)));
        }
    }
    Manifest::from_map(map, ManifestFormat::Mod)
}

/// Strip a trailing `#` comment that is outside a double-quoted string.
fn strip_toml_comment(line: &str) -> &str {
    let mut in_str = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'#' if !in_str => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

fn parse_toml_scalar(raw: &str, key: &str) -> Result<Vec<String>, ProjErr> {
    let v = raw.trim();
    if v.is_empty() {
        return Err(ProjErr::err("MANIFEST", format!("empty value for '{}'", key)));
    }
    if let Some(inner) = v.strip_prefix('[') {
        let inner = inner
            .strip_suffix(']')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("unterminated array for '{}'", key)))?;
        let mut out = Vec::new();
        for item in inner.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            out.push(parse_toml_string(item, key)?);
        }
        return Ok(out);
    }
    Ok(vec![parse_toml_string(v, key)?])
}

fn parse_toml_string(raw: &str, key: &str) -> Result<String, ProjErr> {
    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| {
            ProjErr::err(
                "MANIFEST",
                format!("'{}' must be a quoted string or an array of strings", key),
            )
        })?;
    if inner.contains('\\') {
        return Err(ProjErr::err(
            "MANIFEST",
            format!("escapes are not supported in '{}'", key),
        ));
    }
    if inner.contains('"') {
        return Err(ProjErr::err("MANIFEST", format!("malformed string in '{}'", key)));
    }
    Ok(inner.to_string())
}

pub fn parse_toml_text(text: &str) -> Result<Manifest, ProjErr> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (idx, raw_line) in text.split('\n').enumerate() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            return Err(ProjErr::err(
                "MANIFEST",
                format!("tables are not supported (line {})", idx + 1),
            ));
        }
        let (k, v) = line.split_once('=').ok_or_else(|| {
            ProjErr::err("MANIFEST", format!("missing '=' at line {}", idx + 1))
        })?;
        let k = k.trim();
        if !MANIFEST_KEYS.contains(&k) {
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in laras.toml", k)));
        }
        let values = parse_toml_scalar(v, k)?;
        if map.insert(k.to_string(), values.join(",")).is_some() {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in laras.toml", k)));
        }
    }
    Manifest::from_map(map, ManifestFormat::Toml)
}

pub fn parse_text(text: &str, format: ManifestFormat) -> Result<Manifest, ProjErr> {
    match format {
        ManifestFormat::Mod => parse_mod_text(text),
        ManifestFormat::Toml => parse_toml_text(text),
    }
}

pub fn format_of_path(path: &Path) -> Result<ManifestFormat, ProjErr> {
    match path.extension().and_then(|s| s.to_str()) {
        Some("mod") => Ok(ManifestFormat::Mod),
        Some("toml") => Ok(ManifestFormat::Toml),
        _ => Err(ProjErr::err(
            "MANIFEST",
            format!("'{}' is neither laras.mod nor laras.toml", path.display()),
        )),
    }
}

pub fn parse_path(path: &Path) -> Result<Manifest, ProjErr> {
    let format = format_of_path(path)?;
    let text = fs::read_to_string(path)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot read '{}': {}", path.display(), e)))?;
    parse_text(&text, format)
}

/// Find exactly one manifest in `dir`. Both present is a conflict.
#[cfg(test)]
mod tests {
    use super::*;

    const MOD_TEXT: &str = "profile=0.5\ntarget=baseline64\nos=linux\nabi=sysv64\nfeatures=\nopt=none\nroot=src\nkind=exe\nentry=app.main\npolicy=experimental\ndep=\nnative=\ncaps=stdout\n";

    const TOML_TEXT: &str = "\
# comment
profile = \"0.5\"
target = \"baseline64\"
os = \"linux\"
abi = \"sysv64\"
features = \"\"
opt = \"none\"
root = \"src\"
kind = \"exe\"
entry = \"app.main\"
policy = \"experimental\"
dep = []
native = []
caps = [\"stdout\"] # trailing comment
";

    #[test]
    fn toml_and_mod_share_one_model() {
        let a = parse_toml_text(TOML_TEXT).unwrap();
        let b = parse_mod_text(MOD_TEXT).unwrap();
        assert_eq!(a.to_legacy_text(), b.to_legacy_text());
        assert_eq!(a.caps, vec!["stdout"]);
        assert_eq!(a.format, ManifestFormat::Toml);
    }

    #[test]
    fn toml_rejects_unknown_duplicate_and_unquoted() {
        let unknown = TOML_TEXT.replace("policy = \"experimental\"", "policy = \"experimental\"\nbogus = \"x\"");
        assert!(parse_toml_text(&unknown).unwrap_err().msg.contains("foreign key"));
        let dup = format!("{}profile = \"0.5\"\n", TOML_TEXT);
        assert!(parse_toml_text(&dup).unwrap_err().msg.contains("duplicate key"));
        let bare = TOML_TEXT.replace("target = \"baseline64\"", "target = baseline64");
        assert!(parse_toml_text(&bare).unwrap_err().msg.contains("quoted string"));
        let missing = TOML_TEXT.replace("abi = \"sysv64\"\n", "");
        assert!(parse_toml_text(&missing).unwrap_err().msg.contains("missing required key"));
    }
}

pub fn discover(dir: &Path) -> Result<(Manifest, PathBuf), ProjErr> {
    let toml = dir.join("laras.toml");
    let modf = dir.join("laras.mod");
    let has_toml = toml.is_file();
    let has_mod = modf.is_file();
    match (has_toml, has_mod) {
        (true, true) => Err(ProjErr::err(
            "MANIFEST",
            "both laras.toml and laras.mod are present; keep exactly one",
        )),
        (true, false) => Ok((parse_path(&toml)?, toml)),
        (false, true) => Ok((parse_path(&modf)?, modf)),
        (false, false) => Err(ProjErr::err(
            "MANIFEST",
            format!("no laras.toml or laras.mod in '{}'", dir.display()),
        )),
    }
}
