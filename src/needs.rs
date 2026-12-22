// Some tests need what is not in the repository (README.md, "What is not in here") or not in every computer. Where it is missing they say so and stop:
//   needs!(Assets, Card);
// Only a whole folder that is not there counts. With the folder there, a file missing from it is a fault as ever.
use std::io::Write;
use std::path::Path;

macro_rules! needs {
    ($($what:ident),+) => {
        if crate::needs::missing(&[$(crate::needs::Need::$what),+]) {
            return;
        }
    };
}
pub(crate) enum Need {
    Assets,
    Library,
    Card,
    Windows, // its own renderer, which draws on the processor
    Font,
}
impl Need {
    fn there(&self) -> bool {
        match self {
            Need::Assets => Path::new("assets").is_dir(),
            Need::Library => Path::new("library").is_dir(),
            Need::Card => cfg!(windows) || card(), // on Windows the game is played: no card is a fault there
            Need::Windows => cfg!(windows),
            Need::Font => crate::ui_gpu::FONTS.iter().any(|f| Path::new(f).exists()),
        }
    }
    fn name(&self) -> &'static str {
        match self {
            Need::Assets => "the folder assets/",
            Need::Library => "the folder library/",
            Need::Card => "a graphics card with Vulkan",
            Need::Windows => "Windows",
            Need::Font => "a font (DejaVu Sans)",
        }
    }
}
// asked of the computer itself, whatever dry_run.rs has switched on
fn card() -> bool {
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THERE.get_or_init(|| {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        pollster::block_on(wgpu::Instance::new(desc).request_adapter(&Default::default())).is_ok()
    })
}

pub(crate) fn missing(needs: &[Need]) -> bool {
    let l: Vec<&str> = needs.iter().filter(|n| !n.there()).map(|n| n.name()).collect();
    if !l.is_empty() {
        // not with println!: of a test that passes, that is not shown
        let _ = writeln!(std::io::stderr(), "SKIPPED {}: needs {}", std::thread::current().name().unwrap_or("a test"), l.join(" and "));
    }
    !l.is_empty()
}
