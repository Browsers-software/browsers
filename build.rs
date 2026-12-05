#[cfg(target_os = "windows")]
extern crate winres;

use std::fs;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

fn copy_file_to_target_dir(target_build_path: &Path, file_path_relative: &str) {
    let to_file_path = target_build_path.join(file_path_relative);
    let to_dir_path = to_file_path.parent().unwrap();
    fs::create_dir_all(to_dir_path).unwrap();

    let from_file_path = file_path_relative.to_string();

    match fs::copy(from_file_path.as_str(), to_file_path.as_path()) {
        Ok(file) => file,
        Err(error) => panic!(
            "Problem copying the file {} to {}: {:?}",
            from_file_path.as_str(),
            to_file_path.as_path().to_str().unwrap(),
            error
        ),
    };
}

fn copy_resource(target_build_path: &Path, file_path_relative: &str) {
    let file_path_relative = format!("resources/{file_path_relative}");
    copy_file_to_target_dir(target_build_path, file_path_relative.as_str());
}

fn copy_resources() {
    let target_build_path = get_target_build_path();
    let to_dir = target_build_path.as_path();

    copy_resource(to_dir, "icons/512x512/software.Browsers.png");
    copy_resource(to_dir, "repository/application-repository.toml");
}

fn compile_slint_files() {
    slint_build::compile(".").unwrap();
}

#[cfg(target_os = "macos")]
fn main() {
    compile_slint_files();
    copy_resources();

    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const ROOT_DIR: &str = env!("CARGO_MANIFEST_DIR");
    let template_info_plist_path: PathBuf = Path::new(ROOT_DIR)
        .join("extra")
        .join("macos")
        .join("Info.plist");

    let target_info_plist_dir_path: PathBuf = Path::new(ROOT_DIR)
        .join("target")
        .join("universal-apple-darwin")
        .join("meta");

    let target_info_plist_path: PathBuf = target_info_plist_dir_path.join("Info.plist");

    fs::create_dir_all(target_info_plist_dir_path).unwrap();

    let info_plist_content = fs::read_to_string(template_info_plist_path).unwrap();
    let new_info_plist_content = info_plist_content
        .replace(
            "<string>$CFBundleShortVersion$</string>",
            format!("<string>{VERSION}</string>").as_str(),
        )
        .replace(
            "<string>$CFBundleVersion$</string>",
            format!("<string>{VERSION}</string>").as_str(),
        );

    let mut file = File::create(target_info_plist_path.as_path()).unwrap();
    file.write_all(new_info_plist_content.as_bytes()).unwrap();
}

#[cfg(target_os = "windows")]
fn main() {
    compile_slint_files();

    let mut res = winres::WindowsResource::new();
    res.set_icon("extra/windows/icons/browsers.ico");
    res.compile().unwrap();

    // with +crt-static (.cargo/config.toml) everything is linked statically,
    // this switches the Universal CRT back to the one that comes with Windows
    static_vcruntime::metabuild();
}

#[cfg(target_os = "linux")]
fn main() {
    compile_slint_files();

    // x86_64, aarch64, arm, i686
    // https://doc.rust-lang.org/reference/conditional-compilation.html#target_arch
    let rust_target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();

    let arch_target_dir = get_arch_target_dir();

    create_deb_control(rust_target_arch.as_str(), arch_target_dir.as_path());
    create_rpm_spec(rust_target_arch.as_str(), arch_target_dir.as_path());
}

// e.g target/
//  or target/aarch64-unknown-linux-gnu/
//
// Not derived from OUT_DIR's depth, because Cargo's build directory layout is not stable
// (it changed in Cargo 1.100).
#[cfg(target_os = "linux")]
fn get_arch_target_dir() -> PathBuf {
    const ROOT_DIR: &str = env!("CARGO_MANIFEST_DIR");

    let target_dir = match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => Path::new(ROOT_DIR).join(dir),
        None => Path::new(ROOT_DIR).join("target"),
    };
    let target = std::env::var("TARGET").unwrap();
    let host = std::env::var("HOST").unwrap();
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // With an explicit --target (even the host one) artifacts are in target/<triple>/,
    // which can't be told from TARGET alone when it equals HOST.
    let target_triple_dir = target_dir.join(target.as_str());
    if out_dir.starts_with(&target_triple_dir) || target != host {
        target_triple_dir
    } else {
        target_dir
    }
}

// e.g target/release/
//  or target/aarch64-unknown-linux-gnu/release/
fn get_target_build_path() -> PathBuf {
    // Cargo's layout inside build/ is not stable, so find build/ instead of counting parents.
    // e.g "/target/aarch64-unknown-linux-gnu/release/build/browsers-f4fff742057613df/out" (old)
    //  or "/target/aarch64-unknown-linux-gnu/release/build/browsers/f4fff742057613df/out" (new)
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let out_dir = PathBuf::from(out_dir.as_str());

    let build_dir = out_dir
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .expect("OUT_DIR is not inside a build directory");

    return build_dir.parent().unwrap().to_path_buf();
}

#[cfg(target_os = "linux")]
fn create_deb_control(rust_target_arch: &str, arch_target_dir: &Path) {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const ROOT_DIR: &str = env!("CARGO_MANIFEST_DIR");

    // https://wiki.debian.org/SupportedArchitectures
    let deb_arch = match rust_target_arch {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "arm" => "armhf",
        "i686" => "i386",
        _ => "unknown",
    };

    let template_deb_control_file_path: PathBuf = Path::new(ROOT_DIR)
        .join("extra")
        .join("linux")
        .join("deb")
        .join("DEBIAN")
        .join("template.control");

    // /target/aarch64-unknown-linux-gnu/meta/deb_control
    let target_deb_control_dir_path = arch_target_dir.join("meta").join("deb_control");

    // /target/aarch64-unknown-linux-gnu/meta/deb_control/control
    let target_deb_control_path: PathBuf = target_deb_control_dir_path.join("control");

    fs::create_dir_all(target_deb_control_dir_path).unwrap();

    // 7 MB estimate at the moment
    const INSTALLED_SIZE_KB: &str = "7168";

    let deb_control_content = fs::read_to_string(template_deb_control_file_path).unwrap();
    let new_deb_control_content = deb_control_content
        .replace("€Version€", VERSION)
        .replace("€Architecture€", deb_arch)
        .replace("€InstalledSize€", INSTALLED_SIZE_KB);

    let mut file = File::create(target_deb_control_path.as_path()).unwrap();
    file.write_all(new_deb_control_content.as_bytes()).unwrap();
}

#[cfg(target_os = "linux")]
fn create_rpm_spec(rust_target_arch: &str, arch_target_dir: &Path) {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const ROOT_DIR: &str = env!("CARGO_MANIFEST_DIR");

    let rpm_arch = match rust_target_arch {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        "arm" => "armhfp",
        "i686" => "i386",
        _ => "unknown",
    };

    let template_rpm_control_file_path: PathBuf = Path::new(ROOT_DIR)
        .join("extra")
        .join("linux")
        .join("rpm")
        .join("SPECS")
        .join("template.browsers.spec");

    // /target/aarch64-unknown-linux-gnu/meta/rpm_spec/
    let target_rpm_spec_dir_path = arch_target_dir.join("meta").join("rpm_spec");

    // /target/aarch64-unknown-linux-gnu/meta/rpm_spec/browsers.spec
    let target_rpm_spec_file_path: PathBuf = target_rpm_spec_dir_path.join("browsers.spec");

    fs::create_dir_all(target_rpm_spec_dir_path).unwrap();

    // 7 MB estimate at the moment
    const INSTALLED_SIZE_KB: &str = "7168";

    let rpm_control_content = fs::read_to_string(template_rpm_control_file_path).unwrap();
    let new_rpm_control_content = rpm_control_content
        .replace("€Version€", VERSION)
        .replace("€Architecture€", rpm_arch)
        .replace("€InstalledSize€", INSTALLED_SIZE_KB);

    let mut file = File::create(target_rpm_spec_file_path.as_path()).unwrap();
    file.write_all(new_rpm_control_content.as_bytes()).unwrap();
}
