//! 确定性 roundtrip / fuzz（Phase 1）。
//!
//! 目标：在 CI 内补上「不 panic、不丢字、可逆往返」的随机化覆盖。
//! - 不引入新依赖：使用内联 xorshift64 PRNG。
//! - 不依赖外部语料：片段集覆盖 Markdown、CJK、emoji、CRLF、BOM。
//! - 短跑随 `cargo test --workspace` 执行；长跑为 `#[ignore]`。
//!
//! 运行：
//! ```powershell
//! cargo test -p veil-core --test fuzz_roundtrip -- --nocapture
//! cargo test -p veil-core --release --test fuzz_roundtrip -- --ignored --nocapture
//! ```

use veil_core::{Edit, InlineNode, Range, Session};

/// xorshift64：确定性、可复现、零依赖。
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }

    fn pick<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const PIECES: &[&str] = &[
    "中",
    "文",
    "标点。",
    "，",
    "😀",
    "👨‍👩‍👧‍👦",
    "e\u{301}",
    "\u{200d}",
    "\u{feff}",
    "\r\n",
    "\n",
    "\n\n",
    "\t",
    "    ",
    "# 标题\n",
    "## 二级\n",
    "普通段落。\n",
    "**粗体**",
    "*斜体*",
    "~~删除~~",
    "==高亮==",
    "`code`",
    "```rust\nfn main() {}\n```\n",
    "    indented\n",
    "- 列表项\n",
    "1. 有序项\n",
    "- [ ] 任务\n",
    "> 引用\n",
    "> > 嵌套\n",
    "| a | b |\n| --- | --- |\n| 1 | 2 |\n",
    "[链接](https://example.com)",
    "![alt](img.png)",
    "[^1]: 脚注\n",
    "脚注[^1]",
    "$x^2$",
    "$$\n\\int_0^1 x dx\n$$\n",
    "```mermaid\nflowchart LR\nA-->B\n```\n",
    "---\ntitle: t\n---\n",
    "> [!NOTE]\n> 提示\n",
    "<kbd>Ctrl</kbd>",
    "<sub>2</sub>",
    "<details>\n<summary>展开</summary>\n\n内容\n\n</details>\n",
    "<br>",
    "---\n",
];

const INSERT_PIECES: &[&str] = &[
    "a", "中", "，", "\n", "\r\n", " ", "*", "**", "`", "```", "[", "]", "(", ")", "<", ">", "|",
    "😀", "\u{feff}",
];

fn gen_doc(rng: &mut Rng, max_pieces: usize) -> String {
    let mut out = String::new();
    let target = 8 + rng.below(max_pieces.max(9) - 8);
    for _ in 0..target {
        if out.len() > 3800 {
            break;
        }
        out.push_str(rng.pick(PIECES));
    }
    out
}

fn gen_insert(rng: &mut Rng) -> String {
    let n = 1 + rng.below(6);
    let mut out = String::new();
    for _ in 0..n {
        out.push_str(rng.pick(INSERT_PIECES));
    }
    out
}

fn char_boundaries(s: &str) -> Vec<usize> {
    let mut out: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
    out.push(s.len());
    out
}

fn walk_inlines(nodes: &[InlineNode], text_len: usize) {
    for node in nodes {
        assert!(
            node.range.start <= node.range.end && node.range.end <= text_len,
            "inline range 越界：{:?} len={text_len}",
            node.range
        );
        assert!(
            node.content.start <= node.content.end && node.content.end <= text_len,
            "inline content 越界：{:?} len={text_len}",
            node.content
        );
        walk_inlines(&node.children, text_len);
    }
}

fn walk_blocks(session: &Session) {
    let len = session.text_len();
    for (id, _kind, range) in session.blocks() {
        assert!(
            range.start <= range.end && range.end <= len,
            "block range 越界"
        );
        if let Some(inlines) = session.block_inlines(id) {
            walk_inlines(&inlines, len);
        }
    }
}

fn run_matrix(seeds: u64, edits_per_seed: usize) {
    for seed in 0..seeds {
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1));
        let src = gen_doc(&mut rng, 60);
        let mut session = Session::open(&src);
        assert_eq!(
            session.serialize(),
            src,
            "open→serialize 不一致，seed={seed}"
        );

        let mut reference = src.clone();
        let mut refs = vec![reference.clone()];

        for step in 0..edits_per_seed {
            let boundaries = char_boundaries(&reference);
            let op = rng.below(3);
            let desc;

            // 每次编辑单独成一步，保证 undo/redo 断言可精确对应到 refs 下标。
            session.break_undo_group();

            match op {
                0 => {
                    let at = boundaries[rng.below(boundaries.len())];
                    let text = gen_insert(&mut rng);
                    desc = format!("Insert at={at} text={text:?}");
                    session
                        .apply(Edit::Insert {
                            at,
                            text: text.clone(),
                        })
                        .expect("valid insert");
                    reference.insert_str(at, &text);
                }
                1 if boundaries.len() >= 2 => {
                    let a = rng.below(boundaries.len());
                    let mut b = rng.below(boundaries.len());
                    if a == b {
                        b = (b + 1) % boundaries.len();
                    }
                    let (start, end) = if a < b {
                        (boundaries[a], boundaries[b])
                    } else {
                        (boundaries[b], boundaries[a])
                    };
                    desc = format!("Delete {start}..{end}");
                    session
                        .apply(Edit::Delete {
                            range: Range::new(start, end),
                        })
                        .expect("valid delete");
                    reference.replace_range(start..end, "");
                }
                _ => {
                    let a = boundaries[rng.below(boundaries.len())];
                    let b = boundaries[rng.below(boundaries.len())];
                    let (start, end) = if a <= b { (a, b) } else { (b, a) };
                    let text = gen_insert(&mut rng);
                    desc = format!("Replace {start}..{end} text={text:?}");
                    session
                        .apply(Edit::Replace {
                            range: Range::new(start, end),
                            text: text.clone(),
                        })
                        .expect("valid replace");
                    reference.replace_range(start..end, &text);
                }
            }

            assert_eq!(
                session.serialize(),
                reference,
                "编辑后往返不一致：seed={seed} step={step} {desc}"
            );
            refs.push(reference.clone());

            if step % 5 == 0 {
                walk_blocks(&session);
            }
        }

        // 撤销/重做：按实际 undo_depth 断言到对应历史状态。
        let depth = session.undo_depth();
        let undoable = depth.min(edits_per_seed);
        for i in 0..undoable {
            assert!(
                session.undo().is_some(),
                "undo 缺失：seed={seed} i={i} depth={depth}"
            );
            let expected = &refs[edits_per_seed - 1 - i];
            assert_eq!(
                session.serialize(),
                expected.as_str(),
                "undo 后状态不一致：seed={seed} i={i} depth={depth}"
            );
        }
        for i in 0..undoable {
            assert!(
                session.redo().is_some(),
                "redo 缺失：seed={seed} i={i} depth={depth}"
            );
            let expected = &refs[edits_per_seed - undoable + 1 + i];
            assert_eq!(
                session.serialize(),
                expected.as_str(),
                "redo 后状态不一致：seed={seed} i={i} depth={depth}"
            );
        }
    }
}

#[test]
fn short_roundtrip_matrix() {
    run_matrix(200, 50);
}

#[test]
#[ignore = "长跑 fuzz，本地/夜间执行：cargo test -p veil-core --release --test fuzz_roundtrip -- --ignored"]
fn long_roundtrip_matrix() {
    run_matrix(2000, 200);
    // 探针清单 tools/verify/probe-manifest.json 要求该探针输出 PROBE 行：
    // 它是"真的跑完 2000×200"的唯一机器可验证证据，避免提前 return 被记成 PASS。
    println!("PROBE name=long_roundtrip metric=seeds value=2000 unit=count scope=2000x200");
}

#[test]
fn short_adversarial_inputs_do_not_panic() {
    let cases: Vec<(&str, String)> = vec![
        ("empty", String::new()),
        ("whitespace", "   \n\n\t\n".to_string()),
        ("asterisks", "*".repeat(2_000)),
        ("brackets", "[".repeat(500)),
        (
            "unclosed_fence",
            format!("```\n{}", "code line\n".repeat(1_000)),
        ),
        (
            "table_100_rows",
            format!("| a | b |\n| --- | --- |\n{}", "| 1 | 2 |\n".repeat(100)),
        ),
        ("list_1000", "- 列表项\n".repeat(1_000)),
        ("quote_1000", "> 引用行\n".repeat(1_000)),
        ("single_line_100k", "a".repeat(100_000)),
        (
            "cjk_1000_paragraphs",
            (0..1_000)
                .map(|i| format!("第{i}段中文内容，用于检验长文档。\n\n"))
                .collect(),
        ),
        (
            "crlf_mixed",
            "# 标题\r\n\r\n段落\r\n第二行\n\n- 项\r\n".to_string(),
        ),
        ("bom", "\u{feff}# 标题\n\n正文\n".to_string()),
    ];

    for (name, src) in cases {
        let mut session = Session::open(&src);
        assert_eq!(
            session.serialize(),
            src,
            "case={name} open→serialize 不一致"
        );
        walk_blocks(&session);
        // 一次无害编辑后再往返，确保增量重解析路径也被触达。
        let end = session.text_len();
        session
            .apply(Edit::Insert {
                at: end,
                text: "\n\n尾部".to_string(),
            })
            .expect("append");
        assert!(
            session.serialize().ends_with("\n\n尾部"),
            "case={name} 追加后丢字"
        );
    }
}
