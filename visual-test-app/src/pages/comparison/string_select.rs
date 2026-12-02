use gpui_kit::SharedString;
use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};

#[derive(Clone)]
pub struct StringItem {
    pub title: SharedString,
    pub value: String,
}

impl SearchableListItem for StringItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

impl From<(String, String)> for StringItem {
    fn from((value, title): (String, String)) -> Self {
        Self {
            title: title.into(),
            value,
        }
    }
}

#[derive(Default)]
pub struct StringDelegate {
    pub items: Vec<StringItem>,
}

impl StringDelegate {
    pub fn from_strings(values: impl IntoIterator<Item = String>) -> Self {
        Self {
            items: values
                .into_iter()
                .map(|value| StringItem {
                    title: value.clone().into(),
                    value,
                })
                .collect(),
        }
    }
}

impl SearchableListDelegate for StringDelegate {
    type Item = StringItem;

    fn items_count(&self, _: usize) -> usize {
        self.items.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.items.get(ix.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.items
            .iter()
            .position(|item| item.value() == value)
            .map(IndexPath::new)
    }
}
