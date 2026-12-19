//! AST / 行内结构金样（Phase 1）。
//!
//! 目的：在 HTML 金样与语法矩阵之外，提供一份**人能读、diff 能定位**的结构快照。
//! 只使用 `veil-core` 公开 API：`Session::block_entries()` + `block_inlines()`，
//! 不新增内核 API，不引入新依赖。
//!
//! 更新金样：
//! ```powershell
//! $env:UPDATE_GOLDEN=1; cargo test -p veil-core --test ast_snapshot
//! Remove-Item Env:UPDATE_GOLDEN
//! ```
//!
//! 比对：
//! ```powershell
//! cargo test -p veil-core --test ast_snapshot
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use veil_core::{CalloutRegistry, InlineNode, Session};

/// 一条金样样本。`callouts = true` 时使用自定义 Callout 注册表。
struct Case {
    name: &'static str,
    src: &'static str,
    callouts: bool,
}

const CASES: &[Case] = &[
    Case {
        name: "headings",
        src: "# 一级标题\n\n二级 Setext\n---\n\n### 三级 `code` 标题\n",
        callouts: false,
    },
    Case {
        name: "emphasis",
        src: "**加粗** *斜体* ~~删除~~ ==高亮== ***粗斜***\n",
        callouts: false,
    },
    Case {
        name: "code",
        src: "行内 `let x = 1;` 与 ``a ` b``。\n\n```rust\nfn main() { println!(\"hi\"); }\n```\n",
        callouts: false,
    },
    Case {
        name: "indented-code",
        src: "普通段落\n\n    indented code\n    第二行\n",
        callouts: false,
    },
    Case {
        name: "lists",
        src: "- 无序一\n- 无序二\n  - 嵌套\n\n1. 有序一\n2. 有序二\n\n- [ ] 未完成\n- [x] 已完成\n",
        callouts: false,
    },
    Case {
        name: "blockquote",
        src: "> 引用一\n> > 嵌套引用\n>\n> - 列表\n",
        callouts: false,
    },
    Case {
        name: "table",
        src: "| 左 | 中 | 右 |\n| :-- | :-: | --: |\n| **粗** | `代码` | [链接](https://example.com) |\n",
        callouts: false,
    },
    Case {
        name: "links-images",
        src: "[文本](https://example.com \"标题\") ![alt](img.png) [引用][r]\n\n[r]: https://example.org \"引用标题\"\n",
        callouts: false,
    },
    Case {
        name: "footnotes",
        src: "脚注引用[^1] 与 [^note]。\n\n[^1]: 第一条\n[^note]: 第二条\n",
        callouts: false,
    },
    Case {
        name: "math",
        src: "行内 $x^2 + y^2$ 公式。\n\n$$\n\\int_0^1 x dx\n$$\n",
        callouts: false,
    },
    Case {
        name: "mermaid",
        src: "```mermaid\nflowchart LR\n  A --> B\n```\n",
        callouts: false,
    },
    Case {
        name: "front-matter",
        src: "---\ntitle: 测试\ntags:\n  - a\n  - b\n---\n\n# 正文\n",
        callouts: false,
    },
    Case {
        name: "admonition",
        src: "> [!NOTE]\n> 这是一条提示。\n\n> [!WARNING] 注意\n> 危险操作。\n",
        callouts: false,
    },
    Case {
        name: "callout",
        src: "> [!FIXME] 待修复\n> 这里有问题。\n",
        callouts: true,
    },
    Case {
        name: "details",
        src: "<details>\n<summary>展开</summary>\n\n## 内部标题\n\n内容\n\n</details>\n",
        callouts: false,
    },
    Case {
        name: "inline-html",
        src: "按键 <kbd>Ctrl</kbd>，下标 H<sub>2</sub>O，上标 x<sup>2</sup>，<mark>高亮</mark>，<abbr title=\"HyperText\">HTML</abbr>，<br>换行，<img src=\"a.png\" alt=\"图\">。\n",
        callouts: false,
    },
    Case {
        name: "thematic-break",
        src: "上\n\n---\n\n下\n\n***\n\n___\n",
        callouts: false,
    },
    Case {
        name: "cjk-mixed",
        src: "中文与 English 混排，标点。全角逗号，句号。数字 123 与 emoji 😀。\n\n第二段包含 **粗体中文** 和 `代码`。\n",
        callouts: false,
    },
    Case {
        name: "crlf",
        src: "# 标题\r\n\r\n第一段\r\n第二行\r\n\r\n- 项目\r\n",
        callouts: false,
    },
    Case {
        name: "whitespace-only",
        src: "   \n\n\t\n",
        callouts: false,
    },
    Case {
        name: "empty",
        src: "",
        callouts: false,
    },
];

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/ast")
}

fn dump(src: &str, callouts: Option<&CalloutRegistry>) -> String {
    let session = match callouts {
        Some(c) => Session::open_with_callouts(src, c),
        None => Session::open(src),
    };

    let mut out = String::new();
    for (i, (id, kind, range, container, start_line, end_line)) in
        session.block_entries().into_iter().enumerate()
    {
        out.push_str(&format!(
            "block[{i}] {kind:?} bytes={}..{} container={container:?} lines={start_line}..{end_line}\n",
            range.start, range.end
        ));

        let inlines = session.block_inlines(id).unwrap_or_default();
        for (j, node) in inlines.iter().enumerate() {
            dump_inline(&session, node, &format!("{j}"), 1, &mut out);
        }

        let text = session.text_slice(range).unwrap_or_default();
        out.push_str(&format!("  text: {text:?}\n"));
    }
    out
}

fn dump_inline(session: &Session, node: &InlineNode, path: &str, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    let text = session.text_slice(node.range).unwrap_or_default();
    let url = node.url.as_ref().map(|r| (r.start, r.end));
    let title = node.title.as_ref().map(|r| (r.start, r.end));
    out.push_str(&format!(
        "{indent}inline[{path}] {:?} bytes={}..{} content={}..{} url={url:?} title={title:?} text={text:?}\n",
        node.kind, node.range.start, node.range.end, node.content.start, node.content.end
    ));
    for (i, child) in node.children.iter().enumerate() {
        dump_inline(session, child, &format!("{path}.{i}"), depth + 1, out);
    }
}

fn first_diff(expected: &str, actual: &str) -> String {
    let mut e = expected.lines();
    let mut a = actual.lines();
    let mut line = 1;
    loop {
        match (e.next(), a.next()) {
            (Some(x), Some(y)) if x == y => line += 1,
            (Some(x), Some(y)) => {
                return format!("line {line}:\n  expected: {x}\n  actual:   {y}");
            }
            (Some(x), None) => return format!("line {line}: expected extra line: {x}"),
            (None, Some(y)) => return format!("line {line}: actual extra line: {y}"),
            (None, None) => return "no line difference".to_string(),
        }
    }
}

/// 金样改写审批守卫（对应 P0 审计 F-04）。
///
/// 规则刻意做成"不可静默"：
/// - **CI 中出现 `UPDATE_GOLDEN` / `QA_ALLOW_FAIL` 一律 panic**：门禁不允许自我改写。
/// - 本地必须同时给 `VEIL_QA_APPROVAL=<工单号或说明>`（≥6 字符）才允许改写；
///   审批串会打印进日志，便于事后追溯。
/// - 返回值 Some(审批串) 才表示"允许改写"，None 表示保持只读比对。
fn golden_update_approval() -> Option<String> {
    let ci = std::env::var_os("GITHUB_ACTIONS").is_some() || std::env::var_os("CI").is_some();
    let approval = std::env::var("VEIL_QA_APPROVAL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| value.len() >= 6);
    let update_golden = std::env::var_os("UPDATE_GOLDEN").is_some();
    let allow_fail = std::env::var_os("QA_ALLOW_FAIL").is_some();

    if ci {
        assert!(
            !update_golden,
            "CI 禁止 UPDATE_GOLDEN：金样只能在本地经审批后单独提交，门禁不得改写自己的判据"
        );
        assert!(
            !allow_fail,
            "CI 禁止 QA_ALLOW_FAIL：断言失败不得被环境变量抑制"
        );
        return None;
    }

    if update_golden || allow_fail {
        assert!(
            approval.is_some(),
            "本地改写金样/抑制失败必须设置 VEIL_QA_APPROVAL=<工单号或说明>（≥6 字符）；\
             仅设置 UPDATE_GOLDEN 不足以放行"
        );
    }
    if update_golden {
        approval
    } else {
        None
    }
}

#[test]
fn ast_golden_snapshots_match() {
    let callouts = CalloutRegistry::from_json(
        r##"[{"name":"FIXME","label":"待修复","color":"#c00","icon":"!"}]"##,
    );
    let update = golden_update_approval();
    let update = if let Some(approval) = &update {
        eprintln!("AST golden update approved by VEIL_QA_APPROVAL={approval}");
        true
    } else {
        false
    };
    let dir = golden_dir();
    if update {
        fs::create_dir_all(&dir).expect("create golden dir");
    }

    let mut failures = Vec::new();
    for case in CASES {
        let actual = dump(case.src, case.callouts.then_some(&callouts));
        let path = dir.join(format!("{}.txt", case.name));

        if update {
            fs::write(&path, &actual).expect("write golden");
            continue;
        }

        let expected = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                failures.push(format!(
                    "{}: 缺少金样 {}（{}）。更新命令：$env:UPDATE_GOLDEN=1; cargo test -p veil-core --test ast_snapshot",
                    case.name,
                    path.display(),
                    e
                ));
                continue;
            }
        };

        if expected != actual {
            failures.push(format!(
                "{}: 结构快照不一致\n{}\n  金样：{}\n  更新命令：$env:UPDATE_GOLDEN=1; cargo test -p veil-core --test ast_snapshot",
                case.name,
                first_diff(&expected, &actual),
                path.display()
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "AST 金样失败：\n\n{}",
        failures.join("\n\n")
    );
}
