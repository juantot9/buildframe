//! The files of a big Step as folders, opened one level at a time.

use buildframe_core::Step;

/// The files that are in no folder.
const TOP: &str = "top folder";
/// A big Step takes at most this many rows until the person opens something.
const ROWS: usize = 8;

#[derive(Clone, PartialEq, Debug)]
pub enum Node {
    Folder(String),
    File(usize),
    /// This many folders are not shown, or all are and this row shows fewer again.
    More(usize),
}

pub fn is_under(path: &str, folder: &str) -> bool {
    if folder == TOP {
        !path.contains('/')
    } else {
        path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
    }
}

/// The same for a folder. The top folder holds only files, so no folder is inside it.
pub fn holds_folder(outer: &str, folder: &str) -> bool {
    outer != TOP && is_under(folder, outer)
}
/// Every file inside this folder, however deep.
pub fn under(step: &Step, folder: &str) -> Vec<usize> {
    (0..step.files.len()).filter(|f| is_under(&step.files[*f].path, folder)).collect()
}

/// What is directly inside `folder` ("" is the repository), in reading order. A folder that holds
/// only another folder is joined with it.
fn level(step: &Step, files: &[usize], folder: &str) -> Vec<Node> {
    let skip = if folder.is_empty() || folder == TOP { 0 } else { folder.len() + 1 };
    let mut out: Vec<Node> = Vec::new();
    for file in files {
        let path = &step.files[*file].path;
        let node = match path[skip..].find('/') {
            Some(at) => Node::Folder(path[..skip + at].into()),
            None if folder.is_empty() => Node::Folder(TOP.into()),
            None => Node::File(*file),
        };
        if !out.contains(&node) {
            out.push(node);
        }
    }
    for node in &mut out {
        while let Node::Folder(name) = node
            && name != TOP
        {
            let inside: Vec<usize> = files.iter().copied().filter(|f| is_under(&step.files[*f].path, name)).collect();
            let depth = name.len() + 1;
            let next = |f: &usize| step.files[*f].path[depth..].split_once('/').map(|(folder, _)| folder);
            let Some(only) = next(&inside[0]).filter(|n| inside.iter().all(|f| next(f) == Some(n))) else { break };
            *name = format!("{name}/{only}");
        }
    }
    out
}

/// The rows for these files. `open` says which folders the person opened; "" is the More row.
pub fn rows(step: &Step, files: &[usize], open: &dyn Fn(&str) -> bool, all: bool) -> Vec<Node> {
    let mut top = level(step, files, "");
    // One folder holding everything says nothing: start inside it.
    if let [Node::Folder(only)] = &top[..]
        && only != TOP
    {
        top = level(step, files, &only.clone());
    }
    let folders = top.iter().filter(|n| matches!(n, Node::Folder(_))).count();
    let mut more = None;
    if top.len() > ROWS && folders > 0 && !all {
        let size = |n: &Node| match n {
            Node::Folder(name) => files.iter().filter(|f| is_under(&step.files[**f].path, name)).count(),
            _ => 0,
        };
        let hidden = top.len() - (ROWS - 1);
        more = Some(Node::More(hidden));
        if !open("") {
            // The biggest stay, in reading order.
            let mut order: Vec<usize> = (0..top.len()).collect();
            order.sort_by_key(|i| std::cmp::Reverse(size(&top[*i])));
            let kept = &order[..ROWS - 1];
            top = top.iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, n)| n.clone()).collect();
        }
    }
    let mut out = Vec::new();
    expand(step, files, top, open, all, &mut out);
    out.extend(more);
    out
}

fn expand(step: &Step, files: &[usize], nodes: Vec<Node>, open: &dyn Fn(&str) -> bool, all: bool, out: &mut Vec<Node>) {
    for node in nodes {
        out.push(node.clone());
        if let Node::Folder(name) = &node
            && (all || open(name))
        {
            let inside: Vec<usize> = files.iter().copied().filter(|f| is_under(&step.files[*f].path, name)).collect();
            expand(step, &inside, level(step, &inside, name), open, all, out);
        }
    }
}
