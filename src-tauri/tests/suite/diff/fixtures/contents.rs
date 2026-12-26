use git2::ObjectType;
use trunk_git::object_id::ObjectId;

pub(crate) fn content_id(content: &[u8]) -> ObjectId {
    git2::Oid::hash_object(ObjectType::Blob, content)
        .unwrap()
        .into()
}
