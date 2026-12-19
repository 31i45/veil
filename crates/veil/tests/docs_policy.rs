//! 发布文档措辞守护：隐私 / 安全 / 支持文档与双 README 的存在性及 NOT RUN 披露边界。
//!
//! 读取工作区根目录的 Markdown 文件，不依赖任何运行时能力；第三方许可清单
//! 只校验关键组件名，完整性与新鲜度由 `tools/third_party_notices.ps1 -Check` 负责。
//!
//! 2026-12-18 起增加 `docs/facts/` 单一事实源检查：版本、直接依赖数、advisory 条数、
//! 现行文档代码路径与 D6-02 / D6-03 证据状态必须与清单文件一致。

use std::path::{Path, PathBuf};

/// 工作区根目录：`crates/veil` 上溯两级。
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR 应位于 crates/veil")
        .to_path_buf()
}

/// 读取根目录文档；缺失或不可读时给出可整改的失败信息。
fn read_doc(root: &Path, name: &str) -> String {
    let path = root.join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("缺少或无法读取必备文档 `{name}`（{}）：{e}", path.display()))
}

/// 五个必备文档：隐私、安全、支持与双 README。
const REQUIRED_DOCS: [&str; 5] = [
    "PRIVACY.md",
    "SECURITY.md",
    "SUPPORT.md",
    "README.md",
    "README.zh-CN.md",
];

/// 禁止出现的结论性断言（大小写不敏感）。
const FORBIDDEN_CLAIMS: [&str; 3] = ["已验证零出站", "zero outbound verified", "已验证零业务出站"];

#[test]
fn docs_policy_required_docs_exist_and_are_non_empty() {
    let root = workspace_root();
    let mut problems = Vec::new();

    for name in REQUIRED_DOCS {
        let path = root.join(name);
        match std::fs::read_to_string(&path) {
            Ok(text) if text.trim().is_empty() => {
                problems.push(format!("`{name}` 存在但内容为空"));
            }
            Ok(_) => {}
            Err(e) => problems.push(format!(
                "缺少或无法读取 `{name}`（{}）：{e}",
                path.display()
            )),
        }
    }

    assert!(
        problems.is_empty(),
        "必备文档检查未通过：\n- {}",
        problems.join("\n- ")
    );
}

#[test]
fn docs_policy_forbidden_claims_are_absent() {
    let root = workspace_root();
    let mut violations = Vec::new();

    for name in REQUIRED_DOCS {
        let text = read_doc(&root, name);
        let lowered = text.to_lowercase();
        for phrase in FORBIDDEN_CLAIMS {
            if lowered.contains(&phrase.to_lowercase()) {
                violations.push(format!("`{name}` 含禁止短语「{phrase}」"));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "文档不得出现「已实测零出站」类结论性断言；请改为「设计上不包含遥测/后台更新/后台请求」并注明抓包验证未执行：\n- {}",
        violations.join("\n- ")
    );
}

#[test]
fn docs_policy_privacy_lists_external_verification_items() {
    let root = workspace_root();
    let privacy = read_doc(&root, "PRIVACY.md");

    // 外部验证项必须同时出现，且处于明确的 NOT RUN / 部分完成语境。
    let keywords = [
        ("生产签名", "生产签名"),
        ("SmartScreen", "SmartScreen"),
        ("抓包", "真实网络抓包"),
        ("Actions", "本提交远端 GitHub Actions"),
    ];

    let mut missing = Vec::new();
    for (needle, label) in keywords {
        if !privacy.contains(needle) {
            missing.push(format!("`PRIVACY.md` 缺少 `{needle}`（{label}）"));
        }
    }
    if !privacy.contains("NOT RUN") && !privacy.contains("NOT\u{00A0}RUN") {
        missing.push("`PRIVACY.md` 缺少 `NOT RUN` 标记".to_string());
    }

    assert!(
        missing.is_empty(),
        "隐私文档必须如实覆盖外部验证项（生产签名、真实 SmartScreen、真实抓包、本提交远端 Actions）并保留 NOT RUN 标记：\n- {}",
        missing.join("\n- ")
    );
}

#[test]
fn docs_policy_readmes_list_external_not_run_items() {
    let root = workspace_root();
    let readme_en = read_doc(&root, "README.md");
    let readme_zh = read_doc(&root, "README.zh-CN.md");

    // 自签名流水线与范围受限抓包已执行，因此只保留三项外部 NOT RUN，
    // 同时要求 README 说明抓包范围，避免读者把局部证据当成全场景结论。
    // v3.1.2 起不再把某次运行写成「本提交」的事实，改为指向该 tag 的 Actions run。
    let en_keywords = [
        "production signing",
        "real smartscreen",
        "remote github actions evidence",
        "scoped local packet capture",
    ];
    let zh_keywords = [
        "生产签名",
        "真实 SmartScreen",
        "远端 GitHub Actions 证据",
        "抓包",
    ];

    let mut missing = Vec::new();
    let en_lower = readme_en.to_lowercase();
    for needle in en_keywords {
        if !en_lower.contains(needle) {
            missing.push(format!("`README.md` 缺少英文 NOT RUN 项 `{needle}`"));
        }
    }
    for needle in zh_keywords {
        if !readme_zh.contains(needle) {
            missing.push(format!("`README.zh-CN.md` 缺少中文 NOT RUN 项 `{needle}`"));
        }
    }
    for (name, text) in [("README.md", &readme_en), ("README.zh-CN.md", &readme_zh)] {
        if !text.contains("](PRIVACY.md)") {
            missing.push(format!("`{name}` 缺少指向 `PRIVACY.md` 的链接"));
        }
    }

    assert!(
        missing.is_empty(),
        "双 README 必须列出外部 NOT RUN（生产签名、真实 SmartScreen、远端 Actions）、说明抓包范围并链接隐私文档：\n- {}",
        missing.join("\n- ")
    );
}

#[test]
fn docs_policy_third_party_licenses_cover_bundled_assets() {
    let root = workspace_root();
    let text = read_doc(&root, "THIRD-PARTY-LICENSES.md").to_lowercase();
    let mut missing = Vec::new();
    // 内嵌资产与主要依赖：egui 不在依赖图内（零 GUI 框架），故不要求出现。
    for needle in ["mermaid", "quickjs", "linkedom"] {
        if !text.contains(needle) {
            missing.push(format!("`THIRD-PARTY-LICENSES.md` 缺少 `{needle}`"));
        }
    }
    assert!(
        missing.is_empty(),
        "第三方许可清单必须覆盖内嵌资产与主要依赖（大小写不敏感）：\n- {}",
        missing.join("\n- ")
    );
}

#[test]
fn docs_policy_readmes_link_policy_docs() {
    let root = workspace_root();
    let targets = [
        "PRIVACY.md",
        "SECURITY.md",
        "SUPPORT.md",
        "THIRD-PARTY-LICENSES.md",
    ];

    let mut problems = Vec::new();
    for readme in ["README.md", "README.zh-CN.md"] {
        let text = read_doc(&root, readme);
        for target in targets {
            // 只校验链接文本；文件内容与新鲜度由许可清单测试与发布门禁负责。
            let link = format!("]({target})");
            if !text.contains(&link) {
                problems.push(format!("`{readme}` 缺少指向 `{target}` 的链接 `{link}`"));
            }
        }
    }

    assert!(
        problems.is_empty(),
        "双 README 必须提供隐私、安全、支持与第三方许可入口：\n- {}",
        problems.join("\n- ")
    );
}

/// 现行文档：重构后必须保持代码路径有效。历史 QA / review / ADR 不在本列表内。
/// `docs/design/visual-contract.md` 的路径由 visual-tokens 同批修复；单独 docs patch
/// 会在路径检查失败，验收面是 docs-truth + visual-tokens 合并树。
const LIVING_DOCS: [&str; 14] = [
    "README.md",
    "README.zh-CN.md",
    "SECURITY.md",
    "docs/architecture-layering.md",
    "docs/error-recovery-layering.md",
    "docs/manual-test-veil.md",
    "docs/table-edit-design.md",
    "docs/design/terminology.md",
    "docs/design/exception-states.md",
    "docs/design/visual-contract.md",
    "docs/facts/README.md",
    "docs/facts/status.md",
    "docs/facts/dependencies.md",
    "docs/qa/audit-checklist.md",
];

/// 已过期或不可审计的营销短语，不得出现在现行/策略文档中。
const FORBIDDEN_MARKETING: [&str; 6] = [
    "碾压 67×",
    "碾压级",
    "最快",
    "永久放弃 Linux",
    "永久放弃 macOS/Linux",
    "安装器永远不做",
];

/// 解析 `Cargo.toml` 的 `[workspace.package] version`。
fn workspace_version(root: &Path) -> String {
    let text = read_doc(root, "Cargo.toml");
    let mut in_workspace_package = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_workspace_package = line == "[workspace.package]";
            continue;
        }
        if !in_workspace_package {
            continue;
        }
        if let Some(rest) = line.strip_prefix("version") {
            if let Some(value) = rest.trim_start().strip_prefix('=') {
                return value.trim().trim_matches('"').to_string();
            }
        }
    }
    panic!("`Cargo.toml` 的 `[workspace.package]` 缺少 `version`");
}

/// 解析 `crates/veil/Cargo.toml` 的 `[dependencies]`，排除本地 path 依赖。
fn veil_external_dependencies(root: &Path) -> Vec<String> {
    let text = read_doc(root, "crates/veil/Cargo.toml");
    let mut in_dependencies = false;
    let mut deps = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if !in_dependencies || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || value.contains("path =") {
            continue;
        }
        deps.push(key.to_string());
    }
    deps
}

/// 解析 `deny.toml` 的 `[advisories].ignore` 条目。
fn deny_advisory_ids(root: &Path) -> Vec<String> {
    let text = read_doc(root, "deny.toml");
    let mut in_advisories = false;
    let mut ids = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_advisories = line == "[advisories]";
            continue;
        }
        if !in_advisories {
            continue;
        }
        if let Some(rest) = line.strip_prefix("{ id = \"") {
            if let Some(end) = rest.find('"') {
                ids.push(rest[..end].to_string());
            }
        }
    }
    ids
}

/// 读取 `docs/facts/status.md` 的机器可读事实块。
fn fact_block(root: &Path) -> std::collections::BTreeMap<String, String> {
    let text = read_doc(root, "docs/facts/status.md");
    let mut inside = false;
    let mut facts = std::collections::BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line == "<!-- facts:begin -->" {
            inside = true;
            continue;
        }
        if line == "<!-- facts:end -->" {
            inside = false;
            continue;
        }
        if !inside || !line.starts_with('|') || line.contains("---") {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() == 2 && cells[0] != "key" {
            facts.insert(cells[0].to_string(), cells[1].to_string());
        }
    }
    assert!(
        !facts.is_empty(),
        "`docs/facts/status.md` 缺少 `<!-- facts:begin -->` 机器可读事实块"
    );
    facts
}

/// 从 Markdown 文本中提取 `crates/**/*.rs` 路径（忽略行号与符号后缀）。
fn rust_paths(text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || "`'\"()[]<>，。；：、".contains(c))
    {
        let token = token.trim_end_matches(['.', ',', ';', ')', ':', '|']);
        if !token.starts_with("crates/") {
            continue;
        }
        let path = token.split(':').next().unwrap_or(token);
        if path.ends_with(".rs") {
            paths.push(path.to_string());
        }
    }
    paths
}

#[test]
fn docs_policy_facts_match_manifest_and_deny_toml() {
    let root = workspace_root();
    let facts = fact_block(&root);

    let version = workspace_version(&root);
    assert_eq!(
        facts.get("version").map(String::as_str),
        Some(version.as_str()),
        "`docs/facts/status.md` 的 version 必须等于 `Cargo.toml` 的 `[workspace.package] version`"
    );

    let deps = veil_external_dependencies(&root);
    let declared_deps: usize = facts
        .get("normal_external_deps")
        .expect("facts 缺少 normal_external_deps")
        .parse()
        .expect("normal_external_deps 必须是整数");
    assert_eq!(
        declared_deps,
        deps.len(),
        "产品层外部依赖数不一致：facts={declared_deps}，Cargo.toml={} ({deps:?})",
        deps.len()
    );

    let advisories = deny_advisory_ids(&root);
    let declared_advisories: usize = facts
        .get("advisory_exceptions")
        .expect("facts 缺少 advisory_exceptions")
        .parse()
        .expect("advisory_exceptions 必须是整数");
    assert_eq!(
        declared_advisories,
        advisories.len(),
        "advisory 豁免数不一致：facts={declared_advisories}，deny.toml={} ({advisories:?})",
        advisories.len()
    );

    let facts_deps = read_doc(&root, "docs/facts/dependencies.md");
    for dep in &deps {
        assert!(
            facts_deps.contains(&format!("`{dep}`")),
            "`docs/facts/dependencies.md` 未列出产品依赖 `{dep}`"
        );
    }
    for id in &advisories {
        assert!(
            facts_deps.contains(id),
            "`docs/facts/dependencies.md` 未列出 advisory `{id}`"
        );
    }

    let security = read_doc(&root, "SECURITY.md");
    assert!(
        security.contains(&format!("{declared_deps} 个外部")),
        "`SECURITY.md` 必须按单一事实源写「{declared_deps} 个外部」依赖"
    );
    assert!(
        security.contains("docs/facts/dependencies.md"),
        "`SECURITY.md` 依赖审计必须链接 `docs/facts/dependencies.md`"
    );
    assert!(
        security.contains("rquickjs 0.14.0"),
        "`SECURITY.md` 的 QuickJS 版本必须是 0.14.0"
    );
    for id in &advisories {
        assert!(
            security.contains(id),
            "`SECURITY.md` 未列出当前 advisory `{id}`"
        );
    }
}

#[test]
fn docs_policy_current_version_is_consistent() {
    let root = workspace_root();
    let version = workspace_version(&root);

    for name in ["README.md", "README.zh-CN.md"] {
        let text = read_doc(&root, name);
        assert!(
            text.contains(&format!("v{version}")),
            "`{name}` 必须出现当前版本 `v{version}`"
        );
        assert!(
            !text.contains("current v3.1.4") && !text.contains("当前 v3.1.4"),
            "`{name}` 仍把 v3.1.4 写成当前版本"
        );
    }

    let status = read_doc(&root, "docs/facts/status.md");
    assert!(
        status.contains(&format!("`{version}`")),
        "`docs/facts/status.md` 必须声明当前版本 `{version}`"
    );
}

#[test]
fn docs_policy_living_docs_code_paths_exist() {
    let root = workspace_root();
    let mut missing = Vec::new();

    for name in LIVING_DOCS {
        let text = read_doc(&root, name);
        for path in rust_paths(&text) {
            if !root.join(&path).is_file() {
                missing.push(format!("`{name}` 引用不存在的代码路径 `{path}`"));
            }
        }
    }

    assert!(
        missing.is_empty(),
        "现行文档引用了拆分后已不存在的代码路径（历史 QA/ADR 不在检查范围）：\n- {}",
        missing.join("\n- ")
    );
}

#[test]
fn docs_policy_evidence_statuses_are_unified() {
    let root = workspace_root();
    let facts = fact_block(&root);
    let vocabulary = ["PASS", "ATTESTED", "NOT_RUN"];

    for key in [
        "dpi_d6_02",
        "ime_d6_03",
        "ime_wubi",
        "d6_07",
        "production_signing",
        "real_smartscreen",
        "remote_github_actions",
    ] {
        let value = facts
            .get(key)
            .unwrap_or_else(|| panic!("facts 缺少状态键 `{key}`"));
        assert!(
            vocabulary.contains(&value.as_str()),
            "状态 `{key}={value}` 不在统一词表 PASS / ATTESTED / NOT_RUN 内"
        );
    }
    assert_eq!(facts["dpi_d6_02"], "PASS");
    assert_eq!(facts["ime_d6_03"], "ATTESTED");
    assert_eq!(facts["ime_wubi"], "NOT_RUN");

    let rows = [
        ("docs/qa/audit-checklist.md", "| D6-02 |", "PASS"),
        ("docs/qa/audit-checklist.md", "| D6-03 |", "ATTESTED"),
        (
            "docs/qa/stage1-evaluation-2026-12-07.md",
            "| D6-02 DPI",
            "PASS",
        ),
        (
            "docs/qa/stage1-evaluation-2026-12-07.md",
            "| D6-03 真实 IME",
            "ATTESTED",
        ),
    ];
    for (name, needle, expected) in rows {
        let text = read_doc(&root, name);
        let line = text
            .lines()
            .find(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("`{name}` 缺少包含 `{needle}` 的状态行"));
        assert!(
            line.contains(expected),
            "`{name}` 的 `{needle}` 行状态应为 `{expected}`，实际：{line}"
        );
        assert!(
            !line.contains("PARTIAL"),
            "`{name}` 的 `{needle}` 行仍使用旧状态 PARTIAL：{line}"
        );
    }

    for name in ["README.md", "README.zh-CN.md"] {
        let text = read_doc(&root, name);
        assert!(
            text.contains("ATTESTED") && text.contains("NOT_RUN"),
            "`{name}` 必须使用 ATTESTED / NOT_RUN 标注 DPI/IME 与未执行项"
        );
        assert!(
            text.contains("docs/facts/status.md"),
            "`{name}` 必须链接 `docs/facts/status.md`"
        );
    }
}

#[test]
fn docs_policy_superseded_marketing_claims_are_gone() {
    let root = workspace_root();
    let targets = [
        "README.md",
        "README.zh-CN.md",
        "docs/analysis-architecture-and-competitor-gap.md",
        "docs/04-strategy-execution-plan.md",
        "docs/perfect-writing-surface-strategy.md",
    ];
    let mut violations = Vec::new();

    for name in targets {
        let text = read_doc(&root, name);
        for phrase in FORBIDDEN_MARKETING {
            if text.contains(phrase) {
                violations.push(format!("`{name}` 仍含过期/不可审计措辞「{phrase}」"));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "过期营销或平台承诺必须删除或改为可审计表述（平台与安装器口径以 README / docs/facts 为准）：\n- {}",
        violations.join("\n- ")
    );
}

#[test]
fn docs_policy_release_signing_claims_match_workflow() {
    let root = workspace_root();
    let workflow = read_doc(&root, ".github/workflows/release.yml");

    // 合并后的 release-signing 行为：证书缺失分支必须 exit 1，不能继续发布。
    let extract_block = |needle: &str| -> Option<String> {
        let mut block = Vec::new();
        let mut inside = false;
        for line in workflow.lines() {
            if !inside && line.contains(needle) {
                inside = true;
            }
            if inside {
                block.push(line);
                if line.trim() == "}" {
                    break;
                }
            }
        }
        if block.is_empty() {
            None
        } else {
            Some(block.join("\n"))
        }
    };
    let missing_cert = extract_block("-not $hasCert -and -not $allowUnsigned")
        .or_else(|| extract_block("IsNullOrWhiteSpace($env:VEIL_SIGNING_CERTIFICATE_BASE64)"))
        .expect("release.yml 找不到证书缺失分支");
    assert!(
        !missing_cert.contains("exit 0"),
        "需要 `release-signing` 同批合入：当前 release.yml 证书缺失分支仍是 `UNSIGNED` + `exit 0`，docs patch 单独应用时本测试应失败；实际：\n{missing_cert}"
    );
    assert!(
        missing_cert.contains("exit 1"),
        "合并后的 release.yml 证书缺失分支必须 `exit 1`（构建前失败）；实际：\n{missing_cert}"
    );

    // 发布前必须校验 Authenticode；旧 workflow 没有这一步。
    let before_publish = workflow
        .split("- name: Sign veil.exe")
        .nth(1)
        .and_then(|tail| tail.split("- name: Create GitHub Release").next())
        .unwrap_or("");
    let before_publish_lower = before_publish.to_ascii_lowercase();
    assert!(
        before_publish_lower.contains("assert-veilauthenticodesignature")
            || before_publish_lower.contains("get-authenticodesignature"),
        "合并后的 release.yml 必须在发布前校验 Authenticode（Assert-VeilAuthenticodeSignature / Get-AuthenticodeSignature）；实际未找到"
    );
    assert!(
        before_publish.contains("exit 1") || before_publish.contains("throw"),
        "合并后的 release.yml 在验签失败时必须中止（exit 1 / throw）；实际未找到"
    );

    // 文档必须写成“与 release-signing 同批生效”，并说明单独应用 docs patch 的旧行为。
    for name in [
        "README.md",
        "README.zh-CN.md",
        "SECURITY.md",
        "SUPPORT.md",
        "docs/facts/status.md",
        "docs/review/external-matters.md",
    ] {
        let text = read_doc(&root, name);
        assert!(
            text.contains("release-signing"),
            "`{name}` 必须声明依赖 `release-signing` 同批合入"
        );
        assert!(
            text.contains("同批") || text.contains("same batch"),
            "`{name}` 必须写明 fail-closed 与 `release-signing` 同批生效"
        );
        assert!(
            text.contains("单独应用")
                || text.contains("docs patch alone")
                || text.contains("standalone"),
            "`{name}` 必须说明单独应用 docs patch 时 release.yml 仍是旧行为"
        );
        assert!(
            text.contains("exit 1") || text.contains("exits 1"),
            "`{name}` 必须写明合并后无证书分支 `exit 1`"
        );
        assert!(
            text.contains("UNSIGNED"),
            "`{name}` 必须说明 v3.1.5 仍为 UNSIGNED"
        );
        assert!(
            text.contains("ALLOW_UNSIGNED_BETA"),
            "`{name}` 必须说明 ALLOW_UNSIGNED_BETA 例外不是绕过开关"
        );
        assert!(
            text.contains("不发布")
                || text.contains("not publish")
                || text.contains("never publish"),
            "`{name}` 必须写明 ALLOW_UNSIGNED_BETA 工件不发布"
        );
        for false_claim in ["now fail-closed", "现为 fail-closed", "已实现 fail-closed"] {
            assert!(
                !text.contains(false_claim),
                "`{name}` 不得把 fail-closed 写成单独已生效：「{false_claim}」"
            );
        }
    }
}
/// 第 13 条断言：文档中的 40 位哈希必须是冻结清单里的已知对象。
///
/// 能力边界（经 R19 复核）：只拦截**恰好 40 位**的连续十六进制串，可抓住「把树前缀
/// 拼到另一个提交后缀上但仍写成 40 位」的错值；不拦截两段 40 位直接拼接（80 位连续串）、
/// 用换行/连字符断字的 40 位，以及 64 位 sha256 里的片段。这些边界由本文件末尾的
/// 负向用例锁定，禁止再把本门禁描述成「能抓所有拼接哈希」。
/// 对象缺失只跳过 `git cat-file` 复核，不判负（兼容 shallow CI）。
#[test]
fn docs_policy_hex40_hashes_are_frozen() {
    let root = workspace_root();
    let known_path = root.join("docs/qa/known-hashes.txt");
    let known_text = std::fs::read_to_string(&known_path).unwrap_or_else(|e| {
        panic!(
            "缺少冻结清单 `{}`（第 13 条断言要求）：{e}",
            known_path.display()
        )
    });

    let mut known = std::collections::BTreeSet::new();
    for line in known_text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let token = line.split_whitespace().next().unwrap_or_default();
        if token.len() == 40 && token.chars().all(|c| c.is_ascii_hexdigit()) {
            known.insert(token.to_ascii_lowercase());
        }
    }
    assert!(
        !known.is_empty(),
        "冻结清单 `{}` 不得为空",
        known_path.display()
    );

    let mut files = Vec::new();
    collect_markdown(&root.join("docs"), &mut files);

    let mut problems = Vec::new();
    let mut seen = 0usize;
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        for hash in hex40_candidates(&text) {
            seen += 1;
            if !known.contains(&hash) {
                problems.push(format!(
                    "{}：未登记的 40 位哈希 `{hash}`（请写入 docs/qa/known-hashes.txt 并注明含义）",
                    path.display()
                ));
            }
        }
    }
    assert!(
        seen > 0,
        "在 docs/ 下没有扫描到任何 40 位哈希，扫描逻辑可能已失效（第 13 条断言不允许空跑通过）"
    );

    // 对象存在时复核类型；不存在（shallow clone）不判负。
    for hash in &known {
        let out = std::process::Command::new("git")
            .current_dir(&root)
            .args(["cat-file", "-t", hash.as_str()])
            .output();
        let Ok(out) = out else { continue };
        if !out.status.success() {
            continue;
        }
        let kind = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !matches!(kind.as_str(), "tree" | "commit" | "blob" | "tag") {
            problems.push(format!(
                "known-hashes.txt 中 `{hash}` 的 git 类型异常：`{kind}`"
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "文档哈希冻结校验失败（第 13 条断言）：\n- {}",
        problems.join("\n- ")
    );
}

/// 递归收集 `dir` 下的 `*.md`（跳过隐藏目录）。
fn collect_markdown(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.') {
                collect_markdown(&path, out);
            }
        } else if name.ends_with(".md") {
            out.push(path);
        }
    }
}

/// 取文本中所有**最长**十六进制串里长度恰为 40 的片段（大小写统一为小写）。
///
/// 用「最长串」而不是滑动窗口，是为了不把 64 位 sha256 里的中段误当 40 位哈希。
fn hex40_candidates(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut Vec<String>| {
        if run.len() == 40 && run.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push(run.to_ascii_lowercase());
        }
        run.clear();
    };
    for ch in text.chars() {
        if ch.is_ascii_hexdigit() {
            run.push(ch);
        } else if !run.is_empty() {
            flush(&mut run, &mut out);
        }
    }
    if !run.is_empty() {
        flush(&mut run, &mut out);
    }
    out
}

/// 第 13 条断言的**能力边界**负向用例：锁定 `hex40_candidates` 只识别恰好 40 位的
/// 连续十六进制串。拼接、断字、64 位 sha256 都不在其中，必须靠人工复核。
#[cfg(test)]
mod hex40_parser_negative_cases {
    use super::hex40_candidates;

    const H40: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn exact_40_is_detected() {
        assert_eq!(hex40_candidates(H40), vec![H40.to_string()]);
    }

    #[test]
    fn concatenated_40_hashes_are_not_split() {
        let text = format!("{}{}", H40, H40);
        assert_eq!(text.len(), 80);
        assert!(
            hex40_candidates(&text).is_empty(),
            "80 位连续串不得被截成两个 40 位哈希"
        );
    }

    #[test]
    fn broken_hash_is_not_detected() {
        let hyphenated = format!("{}-{}", &H40[..20], &H40[20..]);
        assert!(
            hex40_candidates(&hyphenated).is_empty(),
            "连字符断字后的两段 20 位不得被拼成 40 位"
        );
        let newline = format!("{}\n{}", &H40[..20], &H40[20..]);
        assert!(
            hex40_candidates(&newline).is_empty(),
            "换行断字后的两段 20 位不得被拼成 40 位"
        );
    }

    #[test]
    fn sha256_is_not_truncated_to_40() {
        let text = format!("{}{}", H40, &H40[..24]);
        assert_eq!(text.len(), 64);
        assert!(
            hex40_candidates(&text).is_empty(),
            "64 位 sha256 不得被截成 40 位哈希"
        );
    }
}
