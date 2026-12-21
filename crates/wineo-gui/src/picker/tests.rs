use std::path::PathBuf;

use super::*;

#[tokio::test]
async fn the_request_carries_the_title_and_whether_it_wants_a_folder() {
    for directory in [false, true] {
        let seen = pick_with("Choose a game".into(), directory, async |request| {
            Ok(Some(PathBuf::from(format!(
                "{}|{}",
                request.title, request.directory
            ))))
        })
        .await;
        assert_eq!(
            seen,
            Ok(Some(PathBuf::from(format!("Choose a game|{directory}"))))
        );
    }
}

#[tokio::test]
async fn cancelling_is_not_an_error() {
    let result = pick_with("t".into(), false, async |_| Ok(None)).await;
    assert_eq!(result, Ok(None));
}

#[tokio::test]
async fn a_chooser_that_cant_open_leaves_the_path_field_message() {
    let result = pick_with("t".into(), true, async |_| Err(unavailable("no app"))).await;
    assert_eq!(
        result,
        Err("File chooser unavailable: no app. Enter a path instead.".into())
    );
}

#[test]
fn a_failure_says_to_enter_a_path() {
    let message = unavailable("boom");
    assert!(message.contains("boom"), "{message}");
    assert!(message.ends_with("Enter a path instead."), "{message}");
}
