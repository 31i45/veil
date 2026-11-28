//! inline 解析（v0 子集 + CommonMark delimiter-run 强调，0c P1 起）。
//
// 语义取舍（逐条钉在测试上）：
// - 两阶段强调：段内扫描产出原子节点（code/math/link/image/strikethrough）与
//   `*`/`_` 分隔符 run，随后按 CommonMark delimiter-run 规则匹配为 Emph/Strong
//   （左右 flanking、`_` intraword 限制、rule of 3、run 按 1/2 拆分自内容侧消费、
//   闭标记左→右就近回溯匹配即嵌套）。强调之外的构造仍递归下降。
// - 空内容不成节点（`****` 为纯文本）；未匹配分隔符落回纯文本。
// - Code/Math 内容原样不嵌套；Math 要求内容非空、首尾非空格、闭 `$` 后非数字
//   （pandoc 规则，避免 `$5 and $6` 误判为公式）。
// - Link 文本可嵌套除 Link 外的任意 inline；URL 扫至首个 `)`，不支持 title。
//   引用式（0c P0-1）：`[text][label]` / `[text][]` / `[text]` shortcut 查文档引用表，
//   节点的 url 指向定义处 dest 的绝对区间；查无定义则整体按纯文本（内部 inline 正常解析）。
//   优先级：inline 链接 > full/collapsed 引用 > shortcut（与 CommonMark 一致）。
// - Image 语法同 Link，alt 允许为空；URL 可空（`![]()` 合法，视图侧无加载键则只显
//   alt）。Image 可出现在 Link 文本内（徽章写法）；alt 为纯文本，不产生子节点
//   （CommonMark：alt = 纯文本内容）。引用式图片 `![alt][label]` / `![alt][]` / `![alt]`
//   同引用式链接（0c P0-1）。
// - Strikethrough（GFM `~~`）仍为朴素最近配对，不参与 delimiter-run（GFM 语料另计）。
// - 裸链接（GFM 自动链接扩展，W1-5）：`scheme://` / `www.` URL 与 `local@domain`
//   邮箱在解析后追加 Link 节点（url 指向源码本身，协议/`mailto:` 由消费侧补全）；
//   尾部标点、`&entity;`、未配对 `)` 按 GFM 规则排除，代码/显式链接/尖括号内不接管。
// - `\` 转义全部 ASCII 标点（CommonMark；0c P1 起由 v0 白名单扩展）。
// - Unicode 标点判定：ASCII 精确命中规范集合；非 ASCII 以「非字母数字且非空白」
//   近似 P/S 类（零依赖取舍：CJK 标点、货币符号均正确，仅 Mn/Cf 等记号类字符
//   邻接 run 时存在理论偏差）。flanking 的空白判定用 char::is_whitespace，
//   比规范的 Zs+\t\n\f\r 多出 \v/NEL，从宽。
// - 递归深度硬上限 MAX_INLINE_DEPTH（B5：超深嵌套不得栈溢出）；分隔符匹配为
//   迭代实现，不受递归上限影响。

mod bare_links;
mod delim;
mod escape;
mod html;
mod link_dest;
mod parser;

#[cfg(test)]
mod tests;

pub(super) use parser::parse_inlines;

#[cfg(test)]
use crate::syntax::model::InlineNode;

/// 紧凑 S-表达式快照：种类 + 各区间 + 递归子节点，一图钉住整棵树。
/// 供本模块与 syntax 状态层（`super`）的测试共用。
#[cfg(test)]
pub(super) fn sexp(ns: &[InlineNode]) -> String {
    ns.iter()
        .map(|n| {
            let mut s = format!(
                "{:?}[{}..{} c={}..{}",
                n.kind, n.range.start, n.range.end, n.content.start, n.content.end
            );
            if let Some(u) = n.url {
                s.push_str(&format!(" url={}..{}", u.start, u.end));
            }
            for c in &n.children {
                s.push(' ');
                s.push_str(&sexp(std::slice::from_ref(c)));
            }
            s.push(']');
            s
        })
        .collect::<Vec<_>>()
        .join(" ")
}
