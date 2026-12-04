//! Whether the provider transport (`crate::usage_http`) sends its requests
//! through the proxy the environment names (`outbound-https-trust`: *A Proxy
//! Is Honoured Only on Request*). It does only while the *Use the
//! environment's proxy* setting is on: where a credential travels is the
//! user's decision, never a side effect of an exported variable. While it is
//! off an exported proxy changes nothing.
//!
//! The proxy itself is ureq's reading of the environment
//! (`Proxy::try_from_env`): `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY`, each
//! in upper then lower case, with `NO_PROXY` honoured. Only an HTTP or HTTPS
//! proxy is taken; ureq's SOCKS support is a feature this crate leaves off.
//! An HTTPS request through one is a `CONNECT` tunnel, so TLS still ends at
//! the provider and `crate::trust_roots` still decides what is trusted. The
//! environment is read once per process; the setting is followed live.
//!
//! `AppService` applies the setting when it starts and whenever it changes
//! ([`apply`]). Each time, at most one line on standard error says what the
//! posture is (`outbound-https-trust`: *The Proxy Posture Is Reported*): that
//! an exported proxy is ignored and where to turn it on, that requests go
//! through the proxy, or that the setting is on with no proxy to use. The
//! line names the variables that are set, never a value, since a proxy URL
//! can hold a password. The terminal frontend's `trust_roots::silence_report`
//! turns it off with the root set's line. The Settings view reads the same
//! posture as [`ProxyConfigView`].
//!
//! The embedded-image transport (`crate::pull_request_content_images`) never
//! asks here: it pins the address it resolved and checked, which a proxy
//! would undo.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use serde::Serialize;
use ureq::{Proxy, ProxyProtocol};

use crate::trust_roots;

/// The variables a proxy is read from, in ureq's order. Each is also read in
/// lower case.
const PROXY_VARIABLES: [&str; 3] = ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"];

/// Whether provider requests go through the environment's proxy now: the
/// setting is on and the environment names a usable one.
static IN_USE: AtomicBool = AtomicBool::new(false);

/// The environment's proxy, read once.
static ENV_PROXY: OnceLock<Option<Proxy>> = OnceLock::new();

/// The proxy setting as the Settings view shows it. Mirrored in
/// `src/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfigView {
    /// Whether the setting is on.
    pub enabled: bool,
    /// The proxy variables set in SpecForge's environment, by their
    /// upper-case names. Never a value.
    pub variables: Vec<String>,
    /// Whether the environment names a proxy this transport can use.
    pub usable: bool,
}

/// Whether provider requests go through the environment's proxy now.
pub(crate) fn in_use() -> bool {
    IN_USE.load(Ordering::Relaxed)
}

/// The environment's proxy, if it names one this transport can use. The first
/// call reads the environment; every later call returns the same answer.
pub(crate) fn from_env() -> Option<Proxy> {
    ENV_PROXY
        .get_or_init(|| usable(Proxy::try_from_env()))
        .clone()
}

/// Makes the setting's value the process's posture, and writes its line.
pub(crate) fn apply(enabled: bool) {
    apply_to(&IN_USE, &current(enabled), trust_roots::report);
}

/// The setting, with what the environment offers it, for the Settings view.
pub(crate) fn view(enabled: bool) -> ProxyConfigView {
    current(enabled).view()
}

/// The posture under the setting's value `enabled`, in this process's
/// environment.
fn current(enabled: bool) -> Posture {
    Posture::read(
        |name| std::env::var(name).ok(),
        enabled,
        from_env().is_some(),
    )
}

/// `proxy` when it is one this transport can use: an HTTP or HTTPS proxy.
fn usable(proxy: Option<Proxy>) -> Option<Proxy> {
    proxy.filter(|proxy| matches!(proxy.protocol(), ProxyProtocol::Http | ProxyProtocol::Https))
}

/// Stores whether `posture` uses the proxy in `in_use`, and writes its line,
/// if it has one, through `report`.
fn apply_to(in_use: &AtomicBool, posture: &Posture, report: impl FnOnce(&str)) {
    in_use.store(posture.in_use(), Ordering::Relaxed);
    if let Some(line) = posture.line() {
        report(&line);
    }
}

/// The setting against one reading of the environment.
#[derive(Debug, PartialEq, Eq)]
struct Posture {
    /// The proxy variables that are set, by their upper-case names.
    set: Vec<&'static str>,
    /// Whether the setting is on.
    enabled: bool,
    /// Whether the environment names a usable proxy.
    usable: bool,
}

impl Posture {
    /// The posture for the setting's value `enabled`: the variables through
    /// `lookup`, and whether the environment's proxy is `usable`.
    fn read(lookup: impl Fn(&str) -> Option<String>, enabled: bool, usable: bool) -> Self {
        let is_set = |name: &str| lookup(name).is_some_and(|value| !value.is_empty());
        let set = PROXY_VARIABLES
            .into_iter()
            .filter(|name| is_set(name) || is_set(&name.to_ascii_lowercase()))
            .collect();
        Self {
            set,
            enabled,
            usable,
        }
    }

    /// Whether provider requests go through the proxy.
    fn in_use(&self) -> bool {
        self.enabled && self.usable
    }

    /// The posture's line, or `None` when there is nothing to say: the
    /// setting is off and no proxy variable is set.
    fn line(&self) -> Option<String> {
        let set = self.set.join(", ");
        if self.in_use() {
            Some(format!(
                "specforge: proxy: provider requests go through the proxy the environment names ({set})"
            ))
        } else if self.enabled {
            Some(
                "specforge: proxy: the proxy setting is on but the environment names no usable proxy, requests go direct"
                    .to_string(),
            )
        } else if self.set.is_empty() {
            None
        } else {
            Some(format!(
                "specforge: proxy: {set} set and ignored, requests go direct; Settings > Integrations > Use the environment's proxy sends provider requests through it"
            ))
        }
    }

    /// The posture as the Settings view shows it.
    fn view(&self) -> ProxyConfigView {
        ProxyConfigView {
            enabled: self.enabled,
            variables: self.set.iter().map(|name| (*name).to_string()).collect(),
            usable: self.usable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An environment holding `pairs`.
    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    const SECRET_URL: &str = "http://user:secret@proxy.corp:8080";

    /// The lines `posture` writes when applied, and what it leaves in the
    /// flag, which starts as `was`.
    fn applied(posture: &Posture, was: bool) -> (bool, Vec<String>) {
        let flag = AtomicBool::new(was);
        let mut lines = Vec::new();
        apply_to(&flag, posture, |line| lines.push(line.to_string()));
        (flag.load(Ordering::Relaxed), lines)
    }

    /// *An exported proxy alone changes nothing*, *An ignored proxy is
    /// named*: with the setting off the proxy is not used, and the line names
    /// the variable and where the setting is, not the value.
    #[test]
    fn an_exported_proxy_is_ignored_and_named() {
        let posture = Posture::read(env(&[("HTTPS_PROXY", SECRET_URL)]), false, true);
        assert!(!posture.in_use());
        let (in_use, lines) = applied(&posture, true);
        assert!(!in_use, "applying an off setting stops the proxy");
        assert_eq!(
            lines,
            [
                "specforge: proxy: HTTPS_PROXY set and ignored, requests go direct; \
              Settings > Integrations > Use the environment's proxy sends provider \
              requests through it"
            ]
        );
        for secret in ["secret", "proxy.corp", "user:", "8080"] {
            assert!(!lines[0].contains(secret), "{secret} in {}", lines[0]);
        }
    }

    /// *The setting sends requests through the proxy*, *A honoured proxy is
    /// reported*.
    #[test]
    fn the_setting_takes_the_proxy_and_says_so() {
        let posture = Posture::read(env(&[("https_proxy", SECRET_URL)]), true, true);
        assert!(posture.in_use());
        let (in_use, lines) = applied(&posture, false);
        assert!(in_use);
        assert_eq!(
            lines,
            [
                "specforge: proxy: provider requests go through the proxy the \
              environment names (HTTPS_PROXY)"
            ]
        );
        assert!(!lines[0].contains("secret") && !lines[0].contains("proxy.corp"));
    }

    /// *The setting without a proxy goes direct*, *A setting without a proxy
    /// is reported*: none set, or one this transport cannot use.
    #[test]
    fn the_setting_without_a_usable_proxy_goes_direct_and_says_so() {
        const LINE: &str = "specforge: proxy: the proxy setting is on but the environment \
                            names no usable proxy, requests go direct";
        for pairs in [&[][..], &[("ALL_PROXY", "socks5://proxy.corp:1080")][..]] {
            let posture = Posture::read(env(pairs), true, false);
            assert!(!posture.in_use());
            assert_eq!(applied(&posture, true), (false, vec![LINE.to_string()]));
        }
    }

    /// *No proxy, no line*: and an empty variable is not a proxy.
    #[test]
    fn no_proxy_and_the_setting_off_says_nothing() {
        for pairs in [&[][..], &[("HTTPS_PROXY", ""), ("http_proxy", "")][..]] {
            let posture = Posture::read(env(pairs), false, false);
            assert!(posture.set.is_empty());
            assert_eq!(applied(&posture, false), (false, Vec::new()));
        }
    }

    /// Every variable that is set is named once, in ureq's order, whichever
    /// case it is spelt in; `NO_PROXY` is not a proxy.
    #[test]
    fn the_line_names_each_set_variable_once() {
        let posture = Posture::read(
            env(&[
                ("http_proxy", SECRET_URL),
                ("HTTP_PROXY", SECRET_URL),
                ("all_proxy", SECRET_URL),
                ("NO_PROXY", "localhost"),
            ]),
            false,
            true,
        );
        assert_eq!(posture.set, ["ALL_PROXY", "HTTP_PROXY"]);
        assert!(posture
            .line()
            .unwrap()
            .starts_with("specforge: proxy: ALL_PROXY, HTTP_PROXY set and ignored"));
    }

    /// A SOCKS proxy is not one this transport can use: ureq parses its URL
    /// whether or not its `socks-proxy` feature is on.
    #[test]
    fn only_an_http_or_https_proxy_is_usable() {
        let proxy = |url: &str| Some(Proxy::new(url).unwrap());
        assert_eq!(usable(proxy(SECRET_URL)), proxy(SECRET_URL));
        assert_eq!(
            usable(proxy("https://proxy.corp:8443")),
            proxy("https://proxy.corp:8443")
        );
        assert_eq!(usable(proxy("socks5://proxy.corp:1080")), None);
        assert_eq!(usable(None), None);
    }

    /// The Settings view gets the setting, the names and whether a proxy is
    /// usable, and nothing of a value.
    #[test]
    fn the_view_carries_names_and_never_a_value() {
        let view = Posture::read(env(&[("HTTPS_PROXY", SECRET_URL)]), true, true).view();
        assert_eq!(
            view,
            ProxyConfigView {
                enabled: true,
                variables: vec!["HTTPS_PROXY".to_string()],
                usable: true,
            }
        );
        let json = serde_json::to_string(&view).unwrap();
        assert_eq!(
            json,
            r#"{"enabled":true,"variables":["HTTPS_PROXY"],"usable":true}"#
        );

        let off = Posture::read(env(&[]), false, false).view();
        assert_eq!(
            off,
            ProxyConfigView {
                enabled: false,
                variables: Vec::new(),
                usable: false,
            }
        );
    }
}
