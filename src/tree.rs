// Directory tree builder: folds a flat sample list into nested folders,
// sorting every level by name so the same input always yields the same tree.
use crate::model::FileSample;

const ROOT_NAME: &str = ".";

#[derive(Clone, Debug)]
pub struct DirectoryNode {
    pub name: String,
    pub path: String,
    pub subdirectories: Vec<DirectoryNode>,
    pub files: Vec<FileSample>,
}

impl DirectoryNode {
    fn new(name: String, path: String) -> Self {
        Self {
            name,
            path,
            subdirectories: Vec::new(),
            files: Vec::new(),
        }
    }
}

fn find_subdirectory(node: &DirectoryNode, name: &str) -> Option<usize> {
    node.subdirectories
        .iter()
        .position(|child| child.name == name)
}

fn sort_tree(node: &mut DirectoryNode) {
    node.files
        .sort_by(|first, second| first.path.cmp(&second.path));
    node.subdirectories
        .sort_by(|first, second| first.name.cmp(&second.name));
    for child in &mut node.subdirectories {
        sort_tree(child);
    }
}

pub fn build_tree(samples: &[FileSample]) -> DirectoryNode {
    let mut root = DirectoryNode::new(ROOT_NAME.to_string(), String::new());
    for sample in samples {
        let segments: Vec<&str> = sample.path.split('/').collect();
        let mut node = &mut root;
        let mut prefix = String::new();
        for segment in segments.iter().take(segments.len().saturating_sub(1)) {
            if prefix.is_empty() {
                prefix = (*segment).to_string();
            } else {
                prefix.push('/');
                prefix.push_str(segment);
            }
            let index = match find_subdirectory(node, segment) {
                Some(index) => index,
                None => {
                    node.subdirectories
                        .push(DirectoryNode::new((*segment).to_string(), prefix.clone()));
                    node.subdirectories.len() - 1
                }
            };
            node = &mut node.subdirectories[index];
        }
        node.files.push(sample.clone());
    }
    sort_tree(&mut root);
    root
}

pub fn count_tree_files(node: &DirectoryNode) -> usize {
    node.files.len()
        + node
            .subdirectories
            .iter()
            .map(count_tree_files)
            .sum::<usize>()
}
