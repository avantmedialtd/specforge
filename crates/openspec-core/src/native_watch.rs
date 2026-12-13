//! The platform's event-driven watcher, with one defect of the pinned
//! `notify` stack kept away from the debouncer.
//!
//! On Linux, `notify` 6 names an event's path by looking its watch descriptor
//! up in its own table. An event still queued for a watch that has just been
//! removed finds no entry, and is delivered with no path at all.
//! `notify-debouncer-full` 0.3 then indexes `paths[0]` unconditionally: the
//! panic kills notify's event thread, and every watch that watcher holds goes
//! silent for the rest of the process. Removing a watch while its directory is
//! busy is routine here (a document watch moves from an ancestor to the
//! directory once it appears; a repository's watches follow its worktrees), so
//! this is reachable in ordinary use, not only in a test.
//!
//! Both crates are held at these versions on purpose (`notify` 8 re-emits the
//! watch roots on every batch on Linux), so the defect is closed here: an event
//! that names no path, and is not a rescan request, is dropped before the
//! debouncer sees it. Nothing is lost by that: with no path there is nothing a
//! consumer could have matched it against.

use std::path::Path;
use std::time::Duration;

use notify::{Config, Event, EventHandler, RecommendedWatcher, RecursiveMode, WatcherKind};
use notify_debouncer_full::{new_debouncer_opt, DebounceEventHandler, Debouncer, FileIdMap};

/// The platform watcher behind [`deliverable`].
pub struct NativeWatcher(RecommendedWatcher);

/// A debouncer over [`NativeWatcher`].
pub type NativeDebouncer = Debouncer<NativeWatcher, FileIdMap>;

/// Whether the debouncer can take this event. A rescan request carries no
/// path by design and is handled before any path is read; an error is not an
/// event at all. Everything else must name a path.
fn deliverable(event: &notify::Result<Event>) -> bool {
    match event {
        Ok(event) => event.need_rescan() || !event.paths.is_empty(),
        Err(_) => true,
    }
}

/// `handler`, seeing only the events the debouncer can take.
fn filtered<F: EventHandler>(mut handler: F) -> impl EventHandler {
    move |event: notify::Result<Event>| {
        if deliverable(&event) {
            handler.handle_event(event);
        }
    }
}

impl notify::Watcher for NativeWatcher {
    fn new<F: EventHandler>(event_handler: F, config: Config) -> notify::Result<Self> {
        RecommendedWatcher::new(filtered(event_handler), config).map(Self)
    }

    fn watch(&mut self, path: &Path, recursive_mode: RecursiveMode) -> notify::Result<()> {
        self.0.watch(path, recursive_mode)
    }

    fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        self.0.unwatch(path)
    }

    fn kind() -> WatcherKind {
        RecommendedWatcher::kind()
    }
}

/// A debounced native watcher holding no watch yet, as
/// `notify_debouncer_full::new_debouncer` builds one.
pub fn new_native_debouncer<F: DebounceEventHandler>(
    debounce: Duration,
    event_handler: F,
) -> Result<NativeDebouncer, notify::Error> {
    new_debouncer_opt::<F, NativeWatcher, FileIdMap>(
        debounce,
        None,
        event_handler,
        FileIdMap::new(),
        Config::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, EventKind, Flag};
    use notify::Watcher;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    fn created(paths: &[&str]) -> Event {
        let mut event = Event::new(EventKind::Create(CreateKind::File));
        for path in paths {
            event = event.add_path(PathBuf::from(path));
        }
        event
    }

    #[test]
    fn an_event_naming_a_path_is_delivered() {
        assert!(deliverable(&Ok(created(&["/repo/a.md"]))));
    }

    #[test]
    fn an_event_naming_no_path_is_dropped() {
        assert!(!deliverable(&Ok(created(&[]))));
    }

    #[test]
    fn a_rescan_request_is_delivered_though_it_names_no_path() {
        let rescan = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert!(rescan.paths.is_empty());
        assert!(deliverable(&Ok(rescan)));
    }

    #[test]
    fn an_error_is_delivered() {
        assert!(deliverable(&Err(notify::Error::generic("lost"))));
    }

    /// The handler the platform watcher is given sees exactly the deliverable
    /// events, in order.
    #[test]
    fn the_wrapped_handler_never_sees_a_path_less_event() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let mut handler = filtered(move |event: notify::Result<Event>| {
            sink.lock()
                .unwrap()
                .push(event.map(|event| event.paths).ok());
        });

        handler.handle_event(Ok(created(&["/repo/a.md"])));
        handler.handle_event(Ok(created(&[])));
        handler.handle_event(Err(notify::Error::generic("lost")));
        handler.handle_event(Ok(created(&["/repo/b.md"])));

        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                Some(vec![PathBuf::from("/repo/a.md")]),
                None,
                Some(vec![PathBuf::from("/repo/b.md")]),
            ]
        );
    }

    /// The wrapper is the platform watcher in every other respect: it reports
    /// that watcher's kind, and a watch or an unwatch it cannot make fails as
    /// the platform's does instead of being swallowed.
    #[test]
    fn watching_and_unwatching_are_the_platform_watchers_own() {
        assert_eq!(NativeWatcher::kind(), RecommendedWatcher::kind());

        let dir = tempfile::tempdir().unwrap();
        let mut watcher = NativeWatcher::new(|_: notify::Result<Event>| {}, Config::default())
            .expect("a watcher can be built");
        assert!(
            watcher
                .watch(&dir.path().join("absent"), RecursiveMode::NonRecursive)
                .is_err(),
            "a path that does not exist cannot be watched"
        );
        assert!(
            watcher.unwatch(dir.path()).is_err(),
            "a path that was never watched cannot be unwatched"
        );
        watcher
            .watch(dir.path(), RecursiveMode::NonRecursive)
            .expect("an existing directory can be watched");
        watcher
            .unwatch(dir.path())
            .expect("a watched directory can be unwatched");
    }

    #[test]
    fn a_new_debouncer_holds_a_working_native_watcher() {
        let dir = tempfile::tempdir().unwrap();
        let mut debouncer = new_native_debouncer(
            Duration::from_millis(50),
            |_: notify_debouncer_full::DebounceEventResult| {},
        )
        .expect("a debouncer can be built");
        debouncer
            .watcher()
            .watch(dir.path(), RecursiveMode::NonRecursive)
            .expect("its watcher watches an existing directory");
    }
}
