/// A value that drops on a thread of its own, so dropping its owner returns at once.
pub(super) struct DetachedDrop<T: Send + 'static>(Option<T>);

impl<T: Send + 'static> DetachedDrop<T> {
    pub(super) const fn new(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T: Send + 'static> Drop for DetachedDrop<T> {
    fn drop(&mut self) {
        let value = self.0.take();
        drop(
            std::thread::Builder::new()
                .name("trunk detached drop".to_string())
                .spawn(move || drop(value)),
        );
    }
}

impl<T: Send + 'static> std::ops::Deref for DetachedDrop<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
            .as_ref()
            .expect("the value is present until the drop")
    }
}

impl<T: Send + 'static> std::ops::DerefMut for DetachedDrop<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0
            .as_mut()
            .expect("the value is present until the drop")
    }
}

#[cfg(test)]
mod tests;
