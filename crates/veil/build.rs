//! Windows 版本资源注入（3d 原生打包）：零新增 crate 依赖。
//!
//! `cargo build --release` 产出的单文件 `veil.exe` 即分发产物（无安装器）；
//! 此处只把 `Cargo.toml` 版本与二进制文件属性对齐（INSTANCE §2「版本号一致性」红线：
//! git tag == workspace version == 产物元数据）。资源编译器 rc.exe 取自 Windows SDK；
//! 正式 Windows MSVC 目标缺 rc.exe 或资源编译失败时**直接构建失败**，不再产出
//! 无图标/无版本资源的静默降级产物。可用 `RC_EXE` 显式指定 rc.exe（CI 会导出）。

use std::path::PathBuf;
use std::process::Command;

/// 图标以设计稿为唯一真源（icons/ 下的多尺寸 ICO）：
/// 资源 ID 1 = 应用图标（面纱垂坠 V），资源 ID 2 = 文档图标（M↓ 折页）。
const APP_ICO: &[u8] = include_bytes!("../../icons/veil.ico");
const DOC_ICO: &[u8] = include_bytes!("../../icons/veil-doc.ico");

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../icons/veil.ico");
    println!("cargo:rerun-if-changed=../../icons/veil-doc.ico");
    println!("cargo:rerun-if-env-changed=RC_EXE");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return; // 仅 MSVC Windows 目标有 VERSIONINFO 资源
    }
    let rc = find_rc().unwrap_or_else(|| {
        panic!(
            "未找到 rc.exe（Windows SDK）。正式 Windows MSVC 构建必须嵌入图标与 VERSIONINFO；\
             请安装 Windows SDK，或通过 RC_EXE 显式指定 rc.exe 路径。"
        )
    });

    let ver = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let nums = version_numbers(&ver);
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR 恒由 cargo 注入"));
    let rc_file = out.join("veil.rc");
    let res_file = out.join("veil.res");
    let ico_file = out.join("veil.ico");
    std::fs::write(&ico_file, APP_ICO).expect("写 veil.ico");
    std::fs::write(out.join("veil-doc.ico"), DOC_ICO).expect("写 veil-doc.ico");
    std::fs::write(&rc_file, rc_source(&ver, nums)).expect("写 veil.rc");

    let output = Command::new(&rc)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(format!("/I{}", out.display()))
        .arg(&rc_file)
        .output()
        .unwrap_or_else(|error| panic!("无法执行 rc.exe（{}）：{error}", rc.display()));
    if !output.status.success() || !res_file.exists() {
        panic!(
            "rc.exe 编译版本资源失败（status={}，res_exists={}）：stdout={} stderr={}",
            output.status,
            res_file.exists(),
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    println!("cargo:rustc-link-arg={}", res_file.display());
}

/// "0.1.0" → [0, 1, 0, 0]（VERSIONINFO 要求四段定点数）。
fn version_numbers(ver: &str) -> [u32; 4] {
    let mut out = [0u32; 4];
    for (i, part) in ver.split('.').take(4).enumerate() {
        out[i] = part
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|d| d.parse().ok())
            .unwrap_or(0);
    }
    out
}

fn rc_source(ver: &str, n: [u32; 4]) -> String {
    format!(
        "#pragma code_page(65001)\n\
         1 ICON \"veil.ico\"\n\
         2 ICON \"veil-doc.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {a},{b},{c},{d}\n\
         PRODUCTVERSION {a},{b},{c},{d}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x00040004L\n\
         FILETYPE 0x00000001L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20 BLOCK \"StringFileInfo\"\n\
         \x20 BEGIN\n\
         \x20   BLOCK \"080404b0\"\n\
         \x20   BEGIN\n\
         \x20     VALUE \"CompanyName\", \"Veil\\0\"\n\
         \x20     VALUE \"FileDescription\", \"Veil Markdown 编辑器\\0\"\n\
         \x20     VALUE \"FileVersion\", \"{ver}\\0\"\n\
         \x20     VALUE \"InternalName\", \"veil\\0\"\n\
         \x20     VALUE \"OriginalFilename\", \"veil.exe\\0\"\n\
         \x20     VALUE \"ProductName\", \"Veil\\0\"\n\
         \x20     VALUE \"ProductVersion\", \"{ver}\\0\"\n\
         \x20   END\n\
         \x20 END\n\
         \x20 BLOCK \"VarFileInfo\"\n\
         \x20 BEGIN\n\
         \x20   VALUE \"Translation\", 0x0804, 1200\n\
         \x20 END\n\
         END\n",
        a = n[0],
        b = n[1],
        c = n[2],
        d = n[3],
    )
}

/// rc.exe 定位：RC_EXE 环境变量 → PATH → Windows SDK（取版本号最大的 x64 目录）。
fn find_rc() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os("RC_EXE") {
        let p = PathBuf::from(raw);
        if p.is_file() {
            return Some(p);
        }
        panic!("RC_EXE 指向的 rc.exe 不存在：{}", p.display());
    }
    if let Some(p) = which("rc.exe") {
        return Some(p);
    }

    let mut kits_roots = Vec::new();
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(root) = std::env::var_os(key) {
            kits_roots.push(PathBuf::from(root).join(r"Windows Kits\10\bin"));
        }
    }
    kits_roots.push(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin"));
    kits_roots.sort();
    kits_roots.dedup();

    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for kits in kits_roots {
        let Ok(entries) = std::fs::read_dir(&kits) else {
            continue;
        };
        for entry in entries.flatten() {
            let cand = entry.path().join("x64").join("rc.exe");
            if !cand.is_file() {
                continue;
            }
            let key = numbers(entry.file_name().to_string_lossy().as_ref());
            if best.as_ref().is_none_or(|(k, _)| &key >= k) {
                best = Some((key, cand));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn numbers(s: &str) -> Vec<u64> {
    s.split('.')
        .filter_map(|p| p.parse().ok())
        .collect::<Vec<u64>>()
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}
