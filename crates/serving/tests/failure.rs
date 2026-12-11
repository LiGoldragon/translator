//! A pair launch's failure is an error in every feature set: its cause is
//! kept in words, and the words are what it displays.

use translator_serving::LaunchFailure;

#[test]
fn a_launch_failure_is_an_error_whose_words_are_its_cause() {
    let cause: Box<dyn std::error::Error> = "no such executable".into();
    let failure = LaunchFailure::from(cause);
    assert_eq!(failure, LaunchFailure("no such executable".into()));
    let error: Box<dyn std::error::Error> = Box::new(failure);
    assert_eq!(error.to_string(), "no such executable");
    assert!(error.source().is_none());
}
