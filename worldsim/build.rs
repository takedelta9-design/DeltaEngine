// Every file in jobs/ and in life/ goes into the program: a new card is a new file and needs no line anywhere else.
use std::path::Path;
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let var = |k: &str| std::env::var(k).unwrap();
    for (folder, out, name) in [("jobs", "cards.rs", "FILES"), ("life", "life.rs", "LIFE")] {
        println!("cargo:rerun-if-changed={folder}");
        let dir = Path::new(&var("CARGO_MANIFEST_DIR")).join(folder);
        let mut files: Vec<_> = std::fs::read_dir(dir).map(|d| d.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
        files.sort();
        let list: String = files.iter().map(|f| format!("    ({:?}, include_str!({:?})),\n", f.file_stem().unwrap().to_string_lossy(), f.display().to_string())).collect();
        std::fs::write(Path::new(&var("OUT_DIR")).join(out), format!("pub const {name}: &[(&str, &str)] = &[\n{list}];\n")).unwrap();
    }
}
