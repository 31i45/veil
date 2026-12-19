//! 诊断（非门禁）：列出 CommonMark Suite B 精确/规范化残余差异。
//!
//! 只用于 Stage 评估与问题单跟踪；门禁仍是 `conformance.rs` 的只升不降基线。
//! 运行：`cargo test -p veil-core --test conformance_residuals -- --ignored --nocapture`

mod common;

use std::fs;
use std::path::Path;

use common::{canonical, export_body};
use veil_core::Session;

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/conformance/examples");

fn first_diff(a: &str, b: &str) -> (usize, String, String) {
    let al: Vec<&str> = a.split('\n').collect();
    let bl: Vec<&str> = b.split('\n').collect();
    for i in 0..al.len().max(bl.len()) {
        let x = al.get(i).copied().unwrap_or("<EOF>");
        let y = bl.get(i).copied().unwrap_or("<EOF>");
        if x != y {
            return (i + 1, x.to_string(), y.to_string());
        }
    }
    (0, String::new(), String::new())
}

#[test]
#[ignore = "诊断用：列出 B 维残余差异，不作为门禁"]
fn list_commonmark_b_residuals() {
    let dir = Path::new(EXAMPLES);
    let index = fs::read_to_string(dir.join("index.tsv")).expect("index.tsv");
    let mut exact_fail = 0usize;
    let mut canon_fail = 0usize;
    let mut ids = Vec::new();
    for line in index.lines() {
        let mut it = line.split('\t');
        let (Some(id), Some(section), Some(_num)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let md = fs::read_to_string(dir.join(format!("{id}.md"))).expect("md");
        let expected = fs::read_to_string(dir.join(format!("{id}.html"))).expect("html");
        let s = Session::open(&md);
        let body = export_body(&s);
        let exp_html = expected.replace("\r\n", "\n");
        let body_html = body.replace("\r\n", "\n");
        if exp_html == body_html {
            continue;
        }
        exact_fail += 1;
        let canon_ok = canonical(&exp_html) == canonical(&body_html);
        if !canon_ok {
            canon_fail += 1;
        }
        ids.push(id.to_string());
        if std::env::var("VEIL_RESIDUAL_DUMP").ok().as_deref() == Some(id) {
            println!("--- #{id} expected ---\n{exp_html}--- actual ---\n{body_html}--- end ---");
        }
        let (ln, a, b) = first_diff(&canonical(&exp_html), &canonical(&body_html));
        println!(
            "=== #{id} [{section}] canon={} line={ln}",
            if canon_ok { "PASS" } else { "FAIL" }
        );
        println!("  expected: {a}");
        println!("  actual  : {b}");
    }
    println!("SUMMARY exact_fail={exact_fail} canon_fail={canon_fail}");
    println!("IDS {}", ids.join(","));
    // 探针清单要求的机器可验证证据：证明 652 例真的扫完了，而不是提前返回。
    println!("PROBE name=commonmark_residuals metric=exact_fail value={exact_fail} unit=count");
}
