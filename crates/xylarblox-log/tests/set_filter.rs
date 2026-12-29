//! A process of its own, because the filter is the process's.

use tracing::{enabled, Level};

/// One callsite asked again after each change, as `trace_mouse` is.
fn mouse() -> bool {
    enabled!(target: "input::mouse", Level::TRACE)
}

#[test]
fn a_running_process_can_be_asked_for_more_and_for_less() {
    std::env::remove_var("XYLARBLOX_ANDROID_LOG");
    assert!(xylarblox_log::set_filter("input=trace").is_err(), "nothing to change before init");
    xylarblox_log::init(false);
    assert!(!mouse());

    xylarblox_log::set_filter("input::mouse=trace").unwrap();
    assert!(mouse() && enabled!(target: "engine", Level::DEBUG), "adds to the default");
    assert_eq!(xylarblox_log::active_filter(), "info,engine=debug,input::mouse=trace");

    assert!(xylarblox_log::set_filter("input=loud").is_err());
    assert!(mouse(), "a bad filter changes nothing");

    xylarblox_log::set_filter("").unwrap();
    assert!(!mouse());
    assert_eq!(xylarblox_log::active_filter(), xylarblox_log::DEFAULT_FILTER);

    xylarblox_log::set_filter(xylarblox_log::DETAILED_FILTER).unwrap();
    assert!(!mouse() && enabled!(target: "startup", Level::DEBUG) && !enabled!(target: "zbus", Level::DEBUG));
}
