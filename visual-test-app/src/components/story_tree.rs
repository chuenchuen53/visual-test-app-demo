use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::{TreeEntry, TreeItem, TreeState};
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Entity, IntoElement, ParentElement, Styled, Window,
    div, px,
};
use std::collections::{BTreeMap, HashSet};

pub const TREE_INDENT: f32 = 16.0;

pub fn story_tree_row(
    id_prefix: &str,
    entry: &TreeEntry,
    selected: bool,
    has_error: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> ListItem {
    story_tree_row_with_trailing(id_prefix, entry, selected, has_error, cx, None, on_click)
}

pub fn story_tree_row_with_trailing(
    id_prefix: &str,
    entry: &TreeEntry,
    selected: bool,
    has_error: bool,
    cx: &App,
    trailing: Option<AnyElement>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> ListItem {
    let label = entry.item().label.clone();
    let id = entry.item().id.clone();
    let depth = entry.depth();
    let folder = entry.is_folder();
    let expanded = entry.is_expanded();
    let primary = cx.theme().primary;
    let danger = cx.theme().danger;

    let content = h_flex()
        .gap_1()
        .items_center()
        .child(div().w(px(TREE_INDENT * depth as f32)))
        .when(folder, |this| {
            this.child(
                Icon::new(if expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small(),
            )
        })
        .when(!folder, |this| {
            this.child(Icon::new(IconName::Bookmark).small().text_color(primary))
        })
        .child(
            div()
                .text_sm()
                .when(depth == 0 && folder, |this| this.font_semibold())
                .child(label.clone()),
        )
        .when(!folder && has_error, |this| {
            this.child(
                Icon::new(IconName::TriangleAlert)
                    .small()
                    .text_color(danger),
            )
        })
        .into_any_element();
    let content = match trailing {
        Some(trailing) => h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .child(div().flex_1().min_w_0().child(content))
            .child(trailing)
            .into_any_element(),
        None => content,
    };

    let row = ListItem::new(ElementId::Name(
        format!("{id_prefix}-story-row-{id}").into(),
    ))
    .accessibility_label(label)
    .selected(selected)
    .px_1()
    .child(content);
    if folder { row } else { row.on_click(on_click) }
}

pub fn expanded_tree_paths(tree_state: &Entity<TreeState>, cx: &App) -> HashSet<String> {
    fn collect(item: &TreeItem, paths: &mut HashSet<String>) {
        if item.is_folder() && item.is_expanded() {
            paths.insert(item.id.to_string());
        }
        for child in &item.children {
            collect(child, paths);
        }
    }

    let state = tree_state.read(cx);
    let mut paths = HashSet::new();
    for ix in 0.. {
        let Some(entry) = state.entry(ix) else {
            break;
        };
        if entry.depth() == 0 {
            collect(entry.item(), &mut paths);
        }
    }
    paths
}

#[derive(Default)]
pub struct StoryTreeNode {
    folders: BTreeMap<String, StoryTreeNode>,
    leaves: BTreeMap<String, String>,
}

pub fn build_story_tree(
    stories: impl IntoIterator<Item = (String, String, String)>,
    expand_all: bool,
    expanded_paths: &HashSet<String>,
) -> Vec<TreeItem> {
    let mut root = StoryTreeNode::default();
    for (id, title, name) in stories {
        let mut node = &mut root;
        for part in title.split('/').filter(|part| !part.is_empty()) {
            node = node.folders.entry(part.to_owned()).or_default();
        }
        node.leaves.insert(name, id);
    }
    build_tree_items(&root, "", expand_all, expanded_paths)
}

fn build_tree_items(
    node: &StoryTreeNode,
    path: &str,
    expand_all: bool,
    expanded_paths: &HashSet<String>,
) -> Vec<TreeItem> {
    let mut items = Vec::new();
    for (name, child) in &node.folders {
        let child_path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        let children = build_tree_items(child, &child_path, expand_all, expanded_paths);
        let label = if path.is_empty() {
            name.to_uppercase()
        } else {
            name.clone()
        };
        let item = TreeItem::new(child_path.clone(), label)
            .expanded(expand_all || expanded_paths.contains(&child_path))
            .children(children);
        items.push(item);
    }
    for (name, id) in &node.leaves {
        items.push(TreeItem::new(id.clone(), name.clone()));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_tree_groups_story_paths_and_preserves_expansion_state() {
        let stories = vec![
            (
                "general-button--main".to_owned(),
                "general/Button".to_owned(),
                "Main".to_owned(),
            ),
            (
                "general-button--loading".to_owned(),
                "general/Button".to_owned(),
                "Loading".to_owned(),
            ),
        ];

        let items = build_story_tree(stories.clone(), false, &HashSet::new());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id.as_ref(), "general");
        assert_eq!(items[0].label.as_ref(), "GENERAL");
        assert!(!items[0].is_expanded());
        assert_eq!(items[0].children[0].id.as_ref(), "general/Button");
        assert_eq!(items[0].children[0].children.len(), 2);
        assert_eq!(
            items[0].children[0].children[1].id.as_ref(),
            "general-button--main"
        );

        let expanded = HashSet::from(["general".to_owned()]);
        let items = build_story_tree(stories.clone(), false, &expanded);
        assert!(items[0].is_expanded());
        assert!(!items[0].children[0].is_expanded());

        let items = build_story_tree(stories, true, &HashSet::new());
        assert!(items[0].is_expanded());
        assert!(items[0].children[0].is_expanded());
    }
}
