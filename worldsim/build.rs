// Every file in jobs/ goes into the program: a new job is a new file and needs no line anywhere else.
use std::path::Path;
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=jobs");
    let var = |k: &str| std::env::var(k).unwrap();
    let dir = Path::new(&var("CARGO_MANIFEST_DIR")).join("jobs");
    let mut files: Vec<_> = std::fs::read_dir(dir).map(|d| d.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
    files.sort();
    let list: String = files.iter().map(|f| format!("    ({:?}, include_str!({:?})),\n", f.file_stem().unwrap().to_string_lossy(), f.display().to_string())).collect();
    std::fs::write(Path::new(&var("OUT_DIR")).join("cards.rs"), format!("pub const FILES: &[(&str, &str)] = &[\n{list}];\n")).unwrap();
}
