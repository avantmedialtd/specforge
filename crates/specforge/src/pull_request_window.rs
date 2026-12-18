//! The pull-request window: one pull request shown apart from the main window
//! (`pull-request-viewer`: *Pull-Request Window*, *Pull-Request Window Title*,
//! *Pull-Request Window Geometry*, *Pull-Request Window Permissions*; design
//! D3).
//!
//! The detached-window helper's second kind (see `reader.rs`, whose machinery
//! it shares): a window labelled `pull-request-<hash>` that loads
//! `index.html?pullRequest=1&at=<address>`, focused rather than opened twice,
//! with a native titlebar and no `CloseRequested` handler, so closing it
//! destroys it. What it adds to a reader:
//!
//! - **Size.** Pull-request windows share one remembered size of their own
//!   (`AppSettings::pull_request_window`), apart from the readers', clamped to
//!   the work area of the launching window's monitor and never smaller than
//!   600×400. A new one is offset only from visible pull-request windows.
//! - **Title.** A stranger wrote the pull request's title, so the window's
//!   title passes through `openspec_app::sanitize_window_title` when the
//!   window is built, and again whenever the page retitles itself, through the
//!   builder's title-change hook. Rust sets it, so the window needs no
//!   permission to set its own title.
//! - **Permissions.** `capabilities/pull-request.json` grants exactly what the
//!   window uses — listening, unlistening, closing itself and the application
//!   commands its root and view call — and none of the dialog, autostart,
//!   notification, menu or tray permissions `main.json` grants the main
//!   window. Its content-security policy is the page's own, installed by
//!   `main.tsx` before the root renders: the shell sets none, so the main
//!   window and readers load what they always have.

use std::sync::Mutex;

use openspec_app::{
    sanitize_window_title, SettingsStore, PULL_REQUEST_WINDOW_MIN_HEIGHT,
    PULL_REQUEST_WINDOW_MIN_WIDTH,
};
use tauri::{AppHandle, Manager, WebviewWindow, Window};

use crate::reader::{open_detached, short_hash, DetachedKind};

/// Every pull-request window's label starts with this. Its own capability
/// matches it, no other capability does, and the window-state plugin skips
/// it, so no per-pull-request entry accumulates.
pub const PULL_REQUEST_LABEL_PREFIX: &str = "pull-request-";

/// The pull-request window, the detached-window helper's second kind.
pub const PULL_REQUEST: DetachedKind = DetachedKind {
    label: pull_request_label,
    owns: is_pull_request_label,
    query_flag: "pullRequest",
    min_size: (
        PULL_REQUEST_WINDOW_MIN_WIDTH,
        PULL_REQUEST_WINDOW_MIN_HEIGHT,
    ),
    size: pull_request_size,
    clamped_to_work_area: true,
};

/// The window label for the pull-request window showing `address_path`, an
/// encoded pull-request address. The browser skin names the pull request's
/// tab from the same hash.
pub fn pull_request_label(address_path: &str) -> String {
    format!("{PULL_REQUEST_LABEL_PREFIX}{}", short_hash(address_path))
}

/// Whether `label` names a pull-request window.
pub fn is_pull_request_label(label: &str) -> bool {
    label.starts_with(PULL_REQUEST_LABEL_PREFIX)
}

fn pull_request_size(settings: &SettingsStore) -> (f64, f64) {
    let geometry = settings.pull_request_window();
    (geometry.width, geometry.height)
}

/// Held from looking for the open window until a new one is built. The
/// command that opens a pull-request window is async, so two quick asks for
/// one pull request run side by side, and without it both could miss the
/// window the other is building. A reader needs none: its command runs on the
/// main thread, one at a time.
static OPENING: Mutex<()> = Mutex::new(());

/// Open — or focus — the pull-request window for `address_path`, asked for by
/// the window `launcher`, whose monitor's work area a new window fits.
///
/// `title` is the frontend's `pullRequestTitle`, which names the window from
/// the moment it is built. It is sanitised here all the same: the page is
/// never the only guard.
pub fn open_pull_request_window(
    app: &AppHandle,
    launcher: &Window,
    address_path: &str,
    title: &str,
) -> tauri::Result<()> {
    let _opening = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    open_detached(
        app,
        &PULL_REQUEST,
        address_path,
        &sanitize_window_title(title),
        Some(launcher),
        |builder| builder.on_document_title_changed(follow_document_title),
    )
}

/// The builder's title-change hook: the native title follows the page's, as
/// [`followed_title`] decides, set from the Rust side.
pub(crate) fn follow_document_title(window: WebviewWindow, document_title: String) {
    let shell_title = &window.app_handle().package_info().name;
    if let Some(title) = followed_title(&document_title, shell_title) {
        let _ = window.set_title(&title);
    }
}

/// The title a pull-request window takes when its page's title becomes
/// `document_title`: that title, sanitised again. `None` keeps the title the
/// window has — for a title that sanitises to nothing or to whitespace alone,
/// either of which would blank the titlebar, and for `shell_title`, the
/// product name every page carries as `index.html`'s own title from the moment
/// it parses until the root names its window, which would otherwise flash in
/// the titlebar of every pull-request window as it opens.
fn followed_title(document_title: &str, shell_title: &str) -> Option<String> {
    let title = sanitize_window_title(document_title);
    (!title.trim().is_empty() && title != shell_title).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{
        allows_navigation, cascade_from, clamp_to_work_area, is_detached_label, reader_label,
        READER,
    };
    use openspec_app::WINDOW_TITLE_CAP;
    use serde_json::Value;

    const ADDRESS: &str = "/pr/github/acme/api/42";

    #[test]
    fn the_label_and_url_name_the_address() {
        let label = pull_request_label(ADDRESS);
        assert_eq!(label, format!("pull-request-{}", short_hash(ADDRESS)));
        assert_eq!((PULL_REQUEST.label)(ADDRESS), label, "the kind's label");
        assert_ne!(
            label,
            pull_request_label("/pr/github/acme/api/43"),
            "different pull requests get different windows"
        );

        let url = PULL_REQUEST.url(ADDRESS);
        assert_eq!(
            url,
            "index.html?pullRequest=1&at=%2Fpr%2Fgithub%2Facme%2Fapi%2F42"
        );
        // What the page reads back: the flag `windowKind` selects the root by,
        // and the address `at` carries, not decoded a level early.
        let spelt = "/pr/bitbucket/my%20team/api/7";
        let page =
            tauri::Url::parse(&format!("tauri://localhost/{}", PULL_REQUEST.url(spelt))).unwrap();
        let query: Vec<(String, String)> = page.query_pairs().into_owned().collect();
        assert_eq!(
            query,
            [
                ("pullRequest".to_string(), "1".to_string()),
                ("at".to_string(), spelt.to_string()),
            ]
        );
    }

    #[test]
    fn labels_use_only_characters_tauri_accepts() {
        for address in [
            ADDRESS,
            "/pr/bitbucket/acme-team/api.service/7",
            "/pr/github/a%20b/c/1",
            "",
        ] {
            let label = pull_request_label(address);
            // A colliding pull request's second window too.
            for label in [label.clone(), format!("{label}-2")] {
                assert!(
                    label
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | ':' | '_')),
                    "label {label:?} contains a character Tauri rejects"
                );
                assert!(is_pull_request_label(&label));
            }
        }
    }

    #[test]
    fn a_small_work_area_clamps_the_remembered_size() {
        assert_eq!(
            clamp_to_work_area((1280.0, 860.0), (1024.0, 700.0)),
            (1024.0, 700.0)
        );
        assert_eq!(
            clamp_to_work_area((1280.0, 860.0), (2560.0, 1415.0)),
            (1280.0, 860.0),
            "a larger work area leaves the size alone"
        );
        assert_eq!(
            clamp_to_work_area((1280.0, 860.0), (1440.0, 700.0)),
            (1280.0, 700.0),
            "each dimension is clamped on its own"
        );
    }

    /// Each kind opens at its own remembered size, never the other's, and the
    /// pull-request setter floors what it stores at the window's own minimum,
    /// 600×400, so a stored size always fits it. Only the pull-request window
    /// is clamped to the work area: readers open as they always have.
    #[test]
    fn each_kind_reads_its_own_size() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsStore::load(dir.path().join("settings.json"));
        settings.set_pull_request_window(1440.0, 900.0).unwrap();
        settings.set_reader_window(700.0, 800.0).unwrap();
        assert_eq!((PULL_REQUEST.size)(&settings), (1440.0, 900.0));
        assert_eq!((READER.size)(&settings), (700.0, 800.0));

        settings.set_pull_request_window(300.0, 200.0).unwrap();
        assert_eq!((PULL_REQUEST.size)(&settings), PULL_REQUEST.min_size);
        assert_eq!(PULL_REQUEST.min_size, (600.0, 400.0));

        const { assert!(PULL_REQUEST.clamped_to_work_area && !READER.clamped_to_work_area) }
    }

    #[test]
    fn the_offset_anchor_and_the_detached_check_tell_the_kinds_apart() {
        let reader = reader_label("/r/specforge/file/README.md");
        let pull_request = pull_request_label(ADDRESS);

        assert!((PULL_REQUEST.owns)(&pull_request));
        assert!(!(PULL_REQUEST.owns)(&reader));
        assert!((READER.owns)(&reader));
        assert!(!(READER.owns)(&pull_request));
        assert!(is_detached_label(&reader));
        assert!(is_detached_label(&pull_request));
        assert!(!is_detached_label("main"));

        // A reader further along than the pull-request window never anchors
        // a pull-request window, nor the reverse.
        let visible = [
            (reader.as_str(), (400.0, 300.0)),
            (pull_request.as_str(), (100.0, 80.0)),
        ];
        assert_eq!(cascade_from(&PULL_REQUEST, visible), Some((124.0, 104.0)));
        assert_eq!(cascade_from(&READER, visible), Some((424.0, 324.0)));
        assert_eq!(
            cascade_from(&PULL_REQUEST, [(reader.as_str(), (400.0, 300.0))]),
            None,
            "with only readers visible, the platform places it"
        );
    }

    /// The window installs the guard the main window and readers do, so a
    /// link the webview follows itself — its native "Open Link" item — never
    /// loads another page in it; only a dev build admits the dev server.
    #[test]
    fn only_the_app_s_own_origin_loads() {
        let loads = |url: &str| allows_navigation(&tauri::Url::parse(url).unwrap());
        assert!(loads(
            "tauri://localhost/index.html?pullRequest=1&at=%2Fpr%2Fgithub%2Facme%2Fapi%2F42"
        ));
        assert!(!loads("https://github.com/acme/api/pull/42"));
        assert!(!loads("http://attacker.example/"));
        assert!(!loads("file:///etc/passwd"));
        assert_eq!(loads("http://localhost:1420/index.html"), cfg!(dev));
    }

    #[test]
    fn the_page_title_is_followed_sanitised_again() {
        assert_eq!(
            followed_title("#42 Add rate limits — acme/api", "SpecForge").as_deref(),
            Some("#42 Add rate limits — acme/api")
        );
        assert_eq!(
            followed_title(
                "#42 Add\u{202e} rate\u{200b} limits\n — acme/api",
                "SpecForge"
            )
            .as_deref(),
            Some("#42 Add rate limits — acme/api"),
            "no override, zero-width space or newline reaches the titlebar"
        );
        let overlong = format!("#42 {} — acme/api", "x".repeat(5_000));
        assert_eq!(
            followed_title(&overlong, "SpecForge")
                .unwrap()
                .chars()
                .count(),
            WINDOW_TITLE_CAP
        );
    }

    #[test]
    fn the_shell_s_own_title_and_an_empty_one_keep_the_window_s_title() {
        assert_eq!(followed_title("SpecForge", "SpecForge"), None);
        assert_eq!(followed_title("", "SpecForge"), None);
        assert_eq!(followed_title("\u{200b}\n", "SpecForge"), None);
        assert_eq!(
            followed_title("\u{200b} \u{202e}", "SpecForge"),
            None,
            "what sanitising leaves of it is a space, which blanks the titlebar too"
        );
        assert_eq!(followed_title(" \u{a0}\u{3000} ", "SpecForge"), None);
    }

    // ---- capabilities ----

    /// The capabilities as the app is built with them.
    const MAIN_CAPABILITY: &str = include_str!("../capabilities/main.json");
    const READER_CAPABILITY: &str = include_str!("../capabilities/reader.json");
    const PULL_REQUEST_CAPABILITY: &str = include_str!("../capabilities/pull-request.json");
    const IMAGE_CAPABILITY: &str = include_str!("../capabilities/image.json");

    /// The nine desktop review-action commands, in `build.rs` spelling.
    const REVIEW_COMMANDS: [&str; 9] = [
        "act_on_pull_request",
        "get_review_action_state",
        "create_review_draft",
        "edit_review_draft",
        "recover_review_draft",
        "start_review_draft_over",
        "submit_review",
        "resume_review_operation",
        "abandon_review_operation",
    ];

    /// The application commands the pull-request window's root and view call,
    /// and no others: the provider flags and snapshots it resolves against, its
    /// detail/file/file-text/image reads, local review-progress operations, its checked
    /// link and zoom-window operations, its remembered-size setter, and the
    /// desktop review actions (`pull-request-actions`: *Application Commands
    /// Are Granted Per Window Kind*), the stored appearance it paints in
    /// (`theme-system`: *The Appearance Persists and Reaches Every Window*),
    /// and the default file filter its Files tab starts on
    /// (`pr-review-workspace`: *A Default File Filter*). It never calls the
    /// pop-out command — the window is already detached — nor any settings
    /// writer, provider-writer, document-read or reader-window command.
    const PULL_REQUEST_COMMANDS: [&str; 33] = [
        "abandon_review_operation",
        "act_on_pull_request",
        "create_review_draft",
        "edit_review_draft",
        "get_appearance",
        "get_bitbucket_config",
        "get_bitbucket_pull_requests",
        "get_default_file_filter",
        "get_document_width",
        "get_github_config",
        "get_github_pull_requests",
        "get_pr_content_loading",
        "get_pull_request_content_image",
        "get_pull_request_detail",
        "get_pull_request_file",
        "get_pull_request_file_image",
        "get_pull_request_file_text",
        "get_pull_request_links",
        "get_review_action_state",
        "get_review_progress",
        "get_workspace_views",
        "list_workspaces",
        "open_image_window",
        "open_pull_request",
        "open_pull_request_link",
        "recover_review_draft",
        "resume_review_operation",
        "set_file_included",
        "set_file_viewed",
        "set_hunk_viewed",
        "set_pull_request_window_size",
        "start_review_draft_over",
        "submit_review",
    ];

    // ---- application-command manifest ----

    /// The command names `build.rs` declares in `APP_COMMANDS`, in declaration
    /// order. The list is a slice of string literals, one per line; anything
    /// else in it fails rather than being silently skipped.
    fn manifest_commands() -> Vec<String> {
        let source = include_str!("../build.rs");
        let list = source
            .split_once("const APP_COMMANDS: &[&str] = &[")
            .expect("build.rs declares APP_COMMANDS")
            .1
            .split_once("];")
            .expect("APP_COMMANDS is a slice")
            .0;
        list.split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                entry
                    .strip_prefix('"')
                    .and_then(|entry| entry.strip_suffix('"'))
                    .unwrap_or_else(|| panic!("{entry:?} is not a command string literal"))
                    .to_string()
            })
            .collect()
    }

    /// The command names `src/lib.rs` registers in `generate_handler!`, in
    /// registration order, with the `commands::` module path removed.
    fn handler_commands() -> Vec<String> {
        let source = include_str!("lib.rs");
        let list = source
            .split_once(".invoke_handler(tauri::generate_handler![")
            .expect("lib.rs registers an invoke handler")
            .1
            .split_once("])")
            .expect("generate_handler! closes")
            .0;
        list.split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                entry
                    .strip_prefix("commands::")
                    .unwrap_or_else(|| panic!("{entry:?} is not a commands:: handler"))
                    .to_string()
            })
            .collect()
    }

    /// The manifest and the invoke handler name exactly the same commands, each
    /// once (`pull-request-actions`: *Application Commands Are Granted Per
    /// Window Kind*). Either list drifting — a handler added to one and not the
    /// other, or a name repeated — fails here before a window silently loses a
    /// command to the ACL.
    #[test]
    fn the_app_manifest_lists_exactly_the_registered_handlers() {
        use std::collections::BTreeSet;

        let manifest = manifest_commands();
        let handlers = handler_commands();

        let mut unique_manifest = manifest.clone();
        unique_manifest.sort();
        unique_manifest.dedup();
        assert_eq!(
            unique_manifest.len(),
            manifest.len(),
            "build.rs repeats a command: {manifest:?}"
        );

        let mut unique_handlers = handlers.clone();
        unique_handlers.sort();
        unique_handlers.dedup();
        assert_eq!(
            unique_handlers.len(),
            handlers.len(),
            "lib.rs registers a command twice: {handlers:?}"
        );

        let manifest_set: BTreeSet<&str> = manifest.iter().map(String::as_str).collect();
        let handler_set: BTreeSet<&str> = handlers.iter().map(String::as_str).collect();
        let unlisted: Vec<&&str> = handler_set.difference(&manifest_set).collect();
        let unregistered: Vec<&&str> = manifest_set.difference(&handler_set).collect();
        assert!(
            unlisted.is_empty() && unregistered.is_empty(),
            "build.rs and generate_handler! drifted; missing from build.rs: {unlisted:?}; \
             absent from generate_handler!: {unregistered:?}"
        );

        assert_eq!(
            handlers.len(),
            110,
            "the 81 handlers that predate the capability and outlived the pull-request panels, \
             its nine review-action handlers, the appearance pair plus three PR loading \
             commands, the file-groups pair, the default-file-filter pair, the proxy \
             setting's pair, the two refresh-interval setters, the draft visibility pair, \
             the two file text reads, the pull-request commits read, and the \
             repository visibility pair"
        );
        for review_command in [
            "act_on_pull_request",
            "get_review_action_state",
            "create_review_draft",
            "edit_review_draft",
            "recover_review_draft",
            "start_review_draft_over",
            "submit_review",
            "resume_review_operation",
            "abandon_review_operation",
        ] {
            assert!(
                handler_set.contains(review_command),
                "{review_command} is not registered"
            );
        }
    }

    fn parse(capability: &str) -> Value {
        serde_json::from_str(capability).expect("a capability is JSON")
    }

    /// A capability's `windows` or `webviews` patterns.
    fn patterns(capability: &Value, key: &str) -> Vec<String> {
        capability[key]
            .as_array()
            .map(|patterns| {
                patterns
                    .iter()
                    .map(|pattern| pattern.as_str().expect("a pattern").to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A capability's permission identifiers, whether each is written as a
    /// string or as an object with scopes.
    fn permissions(capability: &Value) -> Vec<String> {
        capability["permissions"]
            .as_array()
            .expect("a capability lists permissions")
            .iter()
            .map(|permission| {
                permission
                    .as_str()
                    .or_else(|| permission["identifier"].as_str())
                    .expect("a permission names its identifier")
                    .to_string()
            })
            .collect()
    }

    /// Whether `pattern` matches `label` as Tauri matches a capability's
    /// windows: an exact label, or a prefix and one trailing `*`. A pattern
    /// using any other glob syntax fails the test rather than being misread.
    fn matches(pattern: &str, label: &str) -> bool {
        let prefix = pattern.strip_suffix('*');
        assert!(
            !prefix
                .unwrap_or(pattern)
                .contains(['*', '?', '[', ']', '{', '}', '\\']),
            "{pattern:?} uses glob syntax this test does not read"
        );
        match prefix {
            Some(prefix) => label.starts_with(prefix),
            None => pattern == label,
        }
    }

    /// A capability's application-command permissions, sorted: every entry
    /// without a plugin namespace, which Tauri resolves against the app
    /// manifest.
    fn app_permissions(capability: &Value) -> Vec<String> {
        let mut app: Vec<String> = permissions(capability)
            .into_iter()
            .filter(|permission| !permission.contains(':'))
            .collect();
        assert!(
            app.iter()
                .all(|permission| permission.starts_with("allow-")),
            "{} has a non-allow application permission: {app:?}",
            capability["identifier"]
        );
        app.sort();
        app
    }

    /// A capability's plugin and core permissions, in file order.
    fn plugin_permissions(capability: &Value) -> Vec<String> {
        permissions(capability)
            .into_iter()
            .filter(|permission| permission.contains(':'))
            .collect()
    }

    /// The `allow-` spelling of these command names, sorted.
    fn allowed(commands: &[&str]) -> Vec<String> {
        let mut allowed: Vec<String> = commands
            .iter()
            .map(|command| format!("allow-{}", command.replace('_', "-")))
            .collect();
        allowed.sort();
        allowed
    }

    /// Every command `src/api.ts` invokes, read from its
    /// `invokeLogged<…>("…")` calls. The count is pinned so a wrapper that
    /// changes shape — or one that sends a variable command — fails here
    /// rather than silently escaping the coverage check.
    fn frontend_commands() -> Vec<String> {
        use std::collections::BTreeSet;
        let source = include_str!("../../../src/api.ts");
        let mut commands = BTreeSet::new();
        for (index, _) in source.match_indices("invokeLogged") {
            let rest = &source[index + "invokeLogged".len()..];
            let Some(open) = rest.find(">(") else {
                continue;
            };
            let Some(quoted) = rest[open + 2..].trim_start().strip_prefix('"') else {
                continue;
            };
            let Some(end) = quoted.find('"') else {
                continue;
            };
            let command = &quoted[..end];
            assert!(
                !command.is_empty()
                    && command
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit()),
                "{command:?} is not a command name"
            );
            commands.insert(command.to_string());
        }
        assert_eq!(
            commands.len(),
            102,
            "src/api.ts's command wrappers changed shape"
        );
        commands.into_iter().collect()
    }

    #[test]
    fn the_pull_request_capability_grants_exactly_what_the_window_uses() {
        let capability = parse(PULL_REQUEST_CAPABILITY);
        assert_eq!(patterns(&capability, "windows"), ["pull-request-*"]);
        assert!(patterns(&capability, "webviews").is_empty());
        assert_eq!(
            plugin_permissions(&capability),
            [
                "core:event:allow-listen",
                "core:event:allow-unlisten",
                "core:window:allow-close",
            ],
            "the window's exact three plugin permissions"
        );
        assert_eq!(
            app_permissions(&capability),
            allowed(&PULL_REQUEST_COMMANDS)
        );
        assert!(matches("pull-request-*", &pull_request_label(ADDRESS)));
    }

    /// The main window is the complete application surface: every registered
    /// command except the two remembered-size setters only a detached reader or
    /// pull-request window invokes. The plugin grants are the baseline, the
    /// hidden-inset titlebar's two window operations and the folder picker's
    /// dialog — no autostart, notification, menu or tray permission
    /// (`pull-request-actions`: *Application Commands Are Granted Per Window
    /// Kind*).
    #[test]
    fn the_main_capability_grants_every_command_but_the_detached_size_setters() {
        let capability = parse(MAIN_CAPABILITY);
        assert_eq!(patterns(&capability, "windows"), ["main"]);
        assert!(patterns(&capability, "webviews").is_empty());

        let mut expected: Vec<String> = manifest_commands()
            .into_iter()
            .filter(|command| {
                command != "set_reader_window_size" && command != "set_pull_request_window_size"
            })
            .map(|command| format!("allow-{}", command.replace('_', "-")))
            .collect();
        expected.sort();
        assert_eq!(app_permissions(&capability), expected);
        assert_eq!(
            plugin_permissions(&capability),
            [
                "core:default",
                "core:window:allow-start-dragging",
                "core:window:allow-toggle-maximize",
                "dialog:default",
            ]
        );
    }

    /// Review actions are a desktop capability, and only the two windows that
    /// show review state may invoke them: the main window and a detached
    /// pull-request window. A reader or image window is refused by the ACL
    /// before the service method runs (`pull-request-actions`: *Application
    /// Commands Are Granted Per Window Kind*, *Desktop-Only Pull-Request
    /// Reviews*).
    #[test]
    fn review_commands_are_granted_only_to_main_and_pull_request_windows() {
        for (window, source) in [
            ("main", MAIN_CAPABILITY),
            ("pull-request", PULL_REQUEST_CAPABILITY),
            ("reader", READER_CAPABILITY),
            ("image", IMAGE_CAPABILITY),
        ] {
            let app = app_permissions(&parse(source));
            for command in REVIEW_COMMANDS {
                let permission = format!("allow-{}", command.replace('_', "-"));
                assert_eq!(
                    app.contains(&permission),
                    window == "main" || window == "pull-request",
                    "{window} and {command}"
                );
            }
        }
    }

    #[test]
    fn pr_content_commands_keep_detached_permissions_read_only() {
        for (kind, source) in [
            ("main", MAIN_CAPABILITY),
            ("pull-request", PULL_REQUEST_CAPABILITY),
            ("reader", READER_CAPABILITY),
            ("image", IMAGE_CAPABILITY),
        ] {
            let app = app_permissions(&parse(source));
            for command in [
                "get_pr_content_loading",
                "get_pull_request_content_image",
                "set_pr_content_loading",
            ] {
                assert_eq!(
                    app.contains(&format!("allow-{}", command.replace('_', "-"))),
                    kind == "main"
                        || (kind == "pull-request" && command != "set_pr_content_loading"),
                    "{kind}/{command}"
                );
            }
        }
    }

    /// The pull-request window reads the default file filter and never
    /// writes it; only the main window, which holds Settings, writes it.
    #[test]
    fn default_file_filter_is_read_by_pull_request_windows_and_written_by_main() {
        for (kind, source) in [
            ("main", MAIN_CAPABILITY),
            ("pull-request", PULL_REQUEST_CAPABILITY),
            ("reader", READER_CAPABILITY),
            ("image", IMAGE_CAPABILITY),
        ] {
            let app = app_permissions(&parse(source));
            assert_eq!(
                app.contains(&"allow-get-default-file-filter".to_string()),
                kind == "main" || kind == "pull-request",
                "{kind} read"
            );
            assert_eq!(
                app.contains(&"allow-set-default-file-filter".to_string()),
                kind == "main",
                "{kind} write"
            );
        }
    }

    /// Exact frontend call coverage, in both directions: every command a
    /// capability grants is a registered handler, every registered handler is
    /// granted by some window, and every command `src/api.ts` invokes is
    /// granted by one of them. A frontend call added without a capability, or
    /// an allowlist entry with no handler behind it, fails here
    /// (`pull-request-actions`: *Application Commands Are Granted Per Window
    /// Kind*).
    #[test]
    fn every_frontend_command_is_granted_and_every_grant_is_registered() {
        use std::collections::BTreeSet;

        let mut granted: BTreeSet<String> = BTreeSet::new();
        for source in [
            MAIN_CAPABILITY,
            READER_CAPABILITY,
            PULL_REQUEST_CAPABILITY,
            IMAGE_CAPABILITY,
        ] {
            granted.extend(app_permissions(&parse(source)));
        }

        let registered: BTreeSet<String> = manifest_commands()
            .into_iter()
            .map(|command| format!("allow-{}", command.replace('_', "-")))
            .collect();
        let unregistered: Vec<&String> = granted.difference(&registered).collect();
        assert!(
            unregistered.is_empty(),
            "a capability grants an unregistered command: {unregistered:?}"
        );
        let ungranted: Vec<&String> = registered.difference(&granted).collect();
        assert!(ungranted.is_empty(), "no window may invoke: {ungranted:?}");

        for command in frontend_commands() {
            let permission = format!("allow-{}", command.replace('_', "-"));
            assert!(
                granted.contains(&permission),
                "src/api.ts invokes {command}, which no capability grants"
            );
        }
    }

    /// The window patterns are mutually exclusive: each capability reaches
    /// exactly its own window kind's labels, so a reader can never inherit the
    /// main window's commands (or the pull-request window's) through a glob.
    #[test]
    fn each_capability_reaches_exactly_its_own_window_kind() {
        use crate::image_window::image_label;
        let windows = [
            ("main", "main".to_string(), "main", parse(MAIN_CAPABILITY)),
            (
                "reader",
                reader_label("/r/specforge/file/README.md"),
                "reader-*",
                parse(READER_CAPABILITY),
            ),
            (
                "pull-request",
                pull_request_label(ADDRESS),
                "pull-request-*",
                parse(PULL_REQUEST_CAPABILITY),
            ),
            (
                "image",
                image_label("{}"),
                "image-*",
                parse(IMAGE_CAPABILITY),
            ),
        ];
        for (owner, label, pattern, capability) in &windows {
            assert_eq!(patterns(capability, "windows"), [*pattern], "{owner}");
            assert!(patterns(capability, "webviews").is_empty(), "{owner}");
            for (other, other_label, _, other_capability) in &windows {
                for key in ["windows", "webviews"] {
                    for candidate in patterns(other_capability, key) {
                        assert_eq!(
                            matches(&candidate, label),
                            owner == other,
                            "{} reaches {other_label} through {candidate:?}",
                            other_capability["identifier"]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_capability_granting_a_plugin_matches_a_pull_request_window() {
        let label = pull_request_label(ADDRESS);
        let labels = [label.clone(), format!("{label}-2")];
        for source in [MAIN_CAPABILITY, READER_CAPABILITY, PULL_REQUEST_CAPABILITY] {
            let capability = parse(source);
            let grants_a_plugin = plugin_permissions(&capability).iter().any(|permission| {
                ["dialog:", "autostart:", "notification:"]
                    .iter()
                    .any(|plugin| permission.starts_with(plugin))
            });
            if !grants_a_plugin {
                continue;
            }
            for key in ["windows", "webviews"] {
                for pattern in patterns(&capability, key) {
                    for label in &labels {
                        assert!(
                            !matches(&pattern, label),
                            "{} grants a plugin to {label} through {pattern:?}",
                            capability["identifier"]
                        );
                    }
                }
            }
        }
    }

    /// Tauri enables every capability file under `capabilities/` unless the
    /// configuration names its own, so the four files above are every
    /// capability the app has, and the checks above cover them all. A new one
    /// fails here until it is added to them. Hidden files, such as a Finder
    /// `.DS_Store`, are no capability.
    #[test]
    fn the_capabilities_are_these_four() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities");
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "image.json",
                "main.json",
                "pull-request.json",
                "reader.json"
            ]
        );

        let config = parse(include_str!("../tauri.conf.json"));
        assert!(
            config["app"]["security"]["capabilities"].is_null(),
            "tauri.conf.json enables no capability of its own"
        );
    }

    /// The pull-request window's content-security policy is its page's own,
    /// installed by `main.tsx` in that window alone. A policy set by the shell
    /// would govern the main window and readers too, refusing the remote
    /// images and diagrams of the user's own documents (design D10).
    #[test]
    fn the_shell_sets_no_content_security_policy() {
        let config = parse(include_str!("../tauri.conf.json"));
        assert!(config["app"]["security"]["csp"].is_null());
        assert!(config["app"]["security"]["devCsp"].is_null());
    }

    /// `product-identity`: *Positioning Is Consistent Across Product Surfaces*
    /// — the bundle metadata states the proposal-to-pull-request scope and the
    /// precise mutation boundary, and never calls the product a menu-bar
    /// viewer or wholly read-only.
    #[test]
    fn the_bundle_descriptions_state_the_scope_and_boundary() {
        let config = parse(include_str!("../tauri.conf.json"));
        let bundle = &config["bundle"];

        assert_eq!(
            bundle["shortDescription"],
            "SpecForge — follow OpenSpec changes from proposal to pull request, across your repositories"
        );

        let long = bundle["longDescription"]
            .as_str()
            .expect("a long description");
        assert!(long.contains("proposal"));
        assert!(long.contains("pull request"));
        assert!(long.contains("never changes local work or git state"));
        assert!(long.contains(
            "The desktop app and the browser skin post a pull-request review, and only after \
             explicit confirmation; the terminal does not post reviews"
        ));
        assert!(!long.contains("Only the native desktop app"));
        assert!(long.contains("never merges"));

        for description in [bundle["shortDescription"].as_str().unwrap(), long] {
            let lowered = description.to_lowercase();
            assert!(!lowered.contains("menu-bar viewer"));
            assert!(!lowered.contains("read-only"));
        }
    }
}
