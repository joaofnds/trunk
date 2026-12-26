use crate::pacer::Writer;

pub(super) const fn unlocked() -> Writer {
    Writer::Nobody
}

pub(super) const fn locked() -> Writer {
    Writer::Git
}

pub(super) const fn app_writing() -> Writer {
    Writer::App
}
