#![forbid(unsafe_code)]
//! SigmaOS-glx-vendor-libraries — GLVND vendor/ICD inventory.
//!
//! Parses glvnd JSON manifests (egl_vendor.d, glx_vendor.d)
//! and libGL dispatch, reporting which EGL/GLX vendors are
//! registered and whether their libraries resolve.

use std::path::Path;

/// A registered GL vendor.
#[derive(Debug, Clone, PartialEq)]
pub struct Vendor {
    pub file: String,
    pub kind: VendorKind,
    pub library: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VendorKind {
    Egl,
    Glx,
}

/// Extract "library_path" : "..." from a glvnd JSON manifest.
pub fn parse_glvnd_json(text: &str) -> Option<String> {
    // minimal extraction; manifests are simple flat JSON
    for line in text.lines() {
        if let Some(i) = line.find("\"library_path\"") {
            let rest = &line[i + "\"library_path\"".len()..];
            if let Some((_, v)) = rest.split_once(':') {
                // value is a JSON string: extract between first pair of quotes
                if let Some(q1) = v.find('"') {
                    let inner = &v[q1 + 1..];
                    if let Some(q2) = inner.find('"') {
                        let s = &inner[..q2];
                        if !s.is_empty() {
                            return Some(s.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

/// Scan a vendor dir for manifests.
pub fn scan_vendor_dir(dir: &Path, kind: VendorKind) -> Vec<Vendor> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let fname = e.file_name().to_string_lossy().to_string();
        if !fname.ends_with(".json") {
            continue;
        }
        let lib = std::fs::read_to_string(&p)
            .ok()
            .and_then(|t| parse_glvnd_json(&t));
        out.push(Vendor {
            file: fname,
            kind,
            library: lib,
        });
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// Scan both egl_vendor.d and glx_vendor.d under common roots.
pub fn scan_all() -> Vec<Vendor> {
    let mut out = Vec::new();
    for base in ["/usr/share/glvnd", "/etc/glvnd"] {
        out.extend(scan_vendor_dir(
            &Path::new(base).join("egl_vendor.d"),
            VendorKind::Egl,
        ));
        out.extend(scan_vendor_dir(
            &Path::new(base).join("glx_vendor.d"),
            VendorKind::Glx,
        ));
    }
    out
}

/// Check whether a library name resolves via ldconfig cache paths.
pub fn lib_resolves(lib: &str) -> bool {
    // search common lib dirs for the file (or its dev symlink)
    for d in [
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
        "/usr/lib",
    ] {
        if Path::new(&format!("{d}/{lib}")).exists() {
            return true;
        }
    }
    false
}

/// Findings: manifests pointing at missing libs.
pub fn findings(vendors: &[Vendor]) -> Vec<String> {
    vendors
        .iter()
        .filter_map(|v| {
            v.library.as_ref().and_then(|lib| {
                if lib_resolves(lib) {
                    None
                } else {
                    Some(format!("{}: library '{}' not found", v.file, lib))
                }
            })
        })
        .collect()
}

/// Count by kind.
pub fn count_by_kind(vendors: &[Vendor], kind: VendorKind) -> usize {
    vendors.iter().filter(|v| v.kind == kind).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_manifest() {
        let t = "{\n    \"file_format_version\" : \"1.0.0\",\n    \"ICD\" : {\n        \"library_path\" : \"libEGL_mesa.so.0\"\n    }\n}\n";
        assert_eq!(parse_glvnd_json(t), Some("libEGL_mesa.so.0".into()));
    }

    #[test]
    fn missing_lib_finding() {
        let v = vec![Vendor {
            file: "99_fake.json".into(),
            kind: VendorKind::Egl,
            library: Some("libDefinitelyNotHere123.so".into()),
        }];
        assert_eq!(findings(&v).len(), 1);
    }

    #[test]
    fn dir_scan_temp() {
        let d = std::env::temp_dir().join(format!("glvnd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("10_test.json"),
            "{\"ICD\":{\"library_path\":\"libfoo.so\"}}",
        )
        .unwrap();
        std::fs::write(d.join("ignore.txt"), "x").unwrap();
        let v = scan_vendor_dir(&d, VendorKind::Egl);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].library.as_deref(), Some("libfoo.so"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
