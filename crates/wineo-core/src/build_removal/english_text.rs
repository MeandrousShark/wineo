//! Who uses a build that can't be removed, pinned before plan 0084 (see
//! `crate::english_text`).

use super::{Who, in_use};

#[test]
fn a_builds_users_are_joined_by_count() {
    let text = |labels: &[&str]| {
        let users = labels
            .iter()
            .map(|label| Who::Environment((*label).to_owned()).into())
            .collect();
        in_use("GE-Proton9-1", users).to_string()
    };
    assert_eq!(text(&[]), "GE-Proton9-1 is used by another operation.");
    assert_eq!(text(&["a"]), "GE-Proton9-1 is used by a.");
    assert_eq!(text(&["b", "a"]), "GE-Proton9-1 is used by b and a.");
    assert_eq!(
        text(&["b", "a", "installer c"]),
        "GE-Proton9-1 is used by b, a, and installer c."
    );
    let many: Vec<String> = (0..1000).map(|n| format!("g{n}")).collect();
    assert_eq!(
        text(&many.iter().map(String::as_str).collect::<Vec<_>>()),
        format!(
            "GE-Proton9-1 is used by {}, and g999.",
            many[..999].join(", ")
        )
    );
}
