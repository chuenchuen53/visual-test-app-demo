#[derive(Clone, Debug)]
pub enum RemoteData<T> {
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> RemoteData<T> {
    pub fn as_ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            Self::Loading | Self::Failed(_) => None,
        }
    }
}
