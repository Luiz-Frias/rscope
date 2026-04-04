pub(crate) trait TreeRenderNode: Sized {
    fn name(&self) -> &str;
    fn file(&self) -> &str;
    fn line(&self) -> u32;
    fn resolved(&self) -> bool;
    fn children(&self) -> &[Self];
}

pub(crate) fn render_tree_node<T: TreeRenderNode>(
    out: &mut String,
    node: &T,
    prefix: &str,
    is_last: bool,
) {
    let connector = if is_last { "└─" } else { "├─" };
    let resolve_marker = if node.resolved() { "" } else { " [unresolved]" };

    out.push_str(&format!(
        "{prefix}{connector} {} [{}:{}]{resolve_marker}\n",
        node.name(),
        node.file(),
        node.line()
    ));

    let child_prefix = if is_last {
        format!("{prefix}   ")
    } else {
        format!("{prefix}│  ")
    };

    let children = node.children();
    for (i, child) in children.iter().enumerate() {
        let child_is_last = i == children.len() - 1;
        render_tree_node(out, child, &child_prefix, child_is_last);
    }
}
