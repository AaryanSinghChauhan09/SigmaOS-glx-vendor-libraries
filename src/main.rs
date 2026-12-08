#![forbid(unsafe_code)]
use glx_vendor_libraries::*;

fn main() {
    let vendors = scan_all();
    println!(
        "glvnd vendors: {} (egl={}, glx={})",
        vendors.len(),
        count_by_kind(&vendors, VendorKind::Egl),
        count_by_kind(&vendors, VendorKind::Glx)
    );
    for v in &vendors {
        println!(
            "  {:?} {} -> {:?} resolves={}",
            v.kind,
            v.file,
            v.library,
            v.library.as_deref().map(lib_resolves).unwrap_or(false)
        );
    }
    for f in findings(&vendors) {
        println!("finding: {f}");
    }
}
