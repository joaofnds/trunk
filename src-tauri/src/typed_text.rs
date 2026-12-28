use objc2_foundation::{NSDictionary, NSNumber, NSString, NSUserDefaults};

const REWRITES: [&str; 2] = [
    "WebAutomaticQuoteSubstitutionEnabled",
    "WebAutomaticDashSubstitutionEnabled",
];

/// Call before the first web view exists, since `WebKit` reads these once. Without a value
/// it follows the system's settings, which start switched on. A choice made in a field's
/// Substitutions menu is saved and comes before what is registered here.
pub(crate) fn keep_as_typed() {
    let names = REWRITES.map(NSString::from_str);
    let off = NSNumber::new_bool(false);
    let settings = NSDictionary::from_slices(
        &names.each_ref().map(|name| &**name),
        &REWRITES.map(|_| off.as_ref()),
    );

    // SAFETY: the dictionary holds strings and numbers, which are property list types.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&settings) };
}
