use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{self, PathBuf},
};

pub(super) const SHOW_ITEMS: &str = "--show-items";
pub(super) const SHOW_ITEM_PROPERTIES: &str = "--show-item-properties";

#[derive(Debug)]
pub(crate) struct WindowRequest {
    pub(crate) directory: PathBuf,
    pub(crate) action: WindowAction,
}

#[derive(Debug)]
pub(crate) enum WindowAction {
    Browse,
    Reveal(Vec<PathBuf>),
    Properties(PathBuf),
}

pub(crate) fn window_requests(args: &[OsString]) -> Result<Option<Vec<WindowRequest>>, String> {
    let Some((first, rest)) = args.split_first() else {
        return Ok(None);
    };
    let (mode, operands) = match first.to_str() {
        Some("--") => (Mode::Browse, rest),
        Some(SHOW_ITEMS) => (Mode::Reveal, rest),
        Some(SHOW_ITEM_PROPERTIES) => (Mode::Properties, rest),
        _ if first.as_encoded_bytes().starts_with(b"-") => {
            return Err(format!("Unknown argument: {}", first.to_string_lossy()));
        }
        _ => (Mode::Browse, args),
    };
    if operands.is_empty() {
        return Err(format!("Expected at least one path after {}", first.to_string_lossy()));
    }

    let mut seen = HashSet::new();
    let mut requests = Vec::new();
    let mut reveal_groups: HashMap<PathBuf, usize> = HashMap::new();
    for operand in operands {
        let path = path::absolute(operand)
            .map_err(|error| format!("{}: {error}", operand.to_string_lossy()))?;
        if !seen.insert(path.clone()) {
            continue;
        }
        match mode {
            Mode::Browse => requests.push(WindowRequest { directory: path, action: WindowAction::Browse }),
            Mode::Properties => requests.push(WindowRequest {
                directory: path.parent().unwrap_or(&path).to_path_buf(),
                action: WindowAction::Properties(path),
            }),
            Mode::Reveal => {
                let Some(parent) = path.parent() else {
                    requests.push(WindowRequest { directory: path, action: WindowAction::Browse });
                    continue;
                };
                if let Some(&index) = reveal_groups.get(parent) {
                    let WindowAction::Reveal(items) = &mut requests[index].action else {
                        unreachable!("reveal groups index reveal requests");
                    };
                    items.push(path);
                } else {
                    let directory = parent.to_path_buf();
                    reveal_groups.insert(directory.clone(), requests.len());
                    requests.push(WindowRequest { directory, action: WindowAction::Reveal(vec![path]) });
                }
            }
        }
    }
    Ok(Some(requests))
}

enum Mode {
    Browse,
    Reveal,
    Properties,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests(args: &[&str]) -> Result<Option<Vec<WindowRequest>>, String> {
        window_requests(&args.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn distinguishes_session_restore_from_explicit_directories() {
        assert!(requests(&[]).unwrap().is_none());
        let opened = requests(&["folder with spaces", "/other", "folder with spaces"])
            .unwrap().unwrap();
        assert_eq!(opened.iter().map(|request| request.directory.as_path()).collect::<Vec<_>>(),
            [path::absolute("folder with spaces").unwrap(), PathBuf::from("/other")]);
        assert!(opened.iter().all(|request| matches!(request.action, WindowAction::Browse)));
    }

    #[test]
    fn rejects_unknown_options_but_accepts_dash_paths_after_separator() {
        assert!(requests(&["--unknown"]).is_err());
        assert!(requests(&["--"]).is_err());
        let opened = requests(&["--", "--unknown"]).unwrap().unwrap();
        assert_eq!(opened[0].directory, path::absolute("--unknown").unwrap());
    }

    #[test]
    fn reveals_in_first_seen_parent_and_item_order_without_duplicates() {
        let opened = requests(&[SHOW_ITEMS, "/z/second", "/a/only", "/z/first", "/z/second"])
            .unwrap().unwrap();
        assert_eq!(opened.iter().map(|request| request.directory.as_path()).collect::<Vec<_>>(),
            [PathBuf::from("/z"), PathBuf::from("/a")]);
        assert!(matches!(&opened[0].action, WindowAction::Reveal(items)
            if items == &[PathBuf::from("/z/second"), PathBuf::from("/z/first")]));
        assert!(matches!(&opened[1].action, WindowAction::Reveal(items)
            if items == &[PathBuf::from("/a/only")]));
    }

    #[test]
    fn reveals_root_in_a_separate_browse_window() {
        let opened = requests(&[SHOW_ITEMS, "/", "/item", "/"]).unwrap().unwrap();
        assert_eq!(opened.len(), 2);
        assert_eq!(opened[0].directory, PathBuf::from("/"));
        assert!(matches!(opened[0].action, WindowAction::Browse));
        assert!(matches!(&opened[1].action, WindowAction::Reveal(items)
            if items == &[PathBuf::from("/item")]));
    }

    #[test]
    fn properties_uses_each_distinct_item_and_its_parent() {
        let opened = requests(&[SHOW_ITEM_PROPERTIES, "/a/file", "/a/other", "/a/file", "/"])
            .unwrap().unwrap();
        let targets = opened.iter().map(|request| {
            let WindowAction::Properties(item) = &request.action else { panic!("Expected Properties") };
            (request.directory.as_path(), item.as_path())
        }).collect::<Vec<_>>();
        assert_eq!(targets, [
            (path::Path::new("/a"), path::Path::new("/a/file")),
            (path::Path::new("/a"), path::Path::new("/a/other")),
            (path::Path::new("/"), path::Path::new("/")),
        ]);
        assert!(requests(&[SHOW_ITEMS]).is_err());
        assert!(requests(&[SHOW_ITEM_PROPERTIES]).is_err());
    }
}
