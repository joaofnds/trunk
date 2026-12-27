use objc2::ClassType;
use objc2_foundation::NSObject;

use super::available_features;

#[test]
fn finds_no_feature_where_webkit_lists_none() {
    assert!(available_features(NSObject::class()).is_none());
}
