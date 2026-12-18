import { useEffect, useRef, useState } from "react"
import {
    getChatGptQuotaEnabled,
    getBitbucketPullRequests,
    getClaudeQuotaEnabled,
    getGithubPullRequests,
    getProxyConfig,
    getReviewFileGroups,
    getReviewSkipPatterns,
    onReviewFileGroupsChanged,
    onReviewSkipPatternsChanged,
    setBitbucketCredentials,
    setBitbucketEnabled,
    setBitbucketRefreshSecs,
    setChatGptQuotaEnabled,
    setClaudeQuotaEnabled,
    setGithubEnabled,
    setGithubRefreshSecs,
    setGithubToken,
    setUseEnvProxy,
    setReviewFileGroups,
    setReviewSkipPatterns,
} from "../../api"
import {
    groupErrorAt,
    groupRefusalText,
    movedPlace,
    type MoveDirection,
    offeredRepositories,
    repositoryKey,
    repositoryLabel,
    withRepositoryGroups,
    withAddedGroup,
    withGroupName,
    withGroupPatterns,
    withMovedGroup,
    withoutGroup,
} from "../../fileGroups"
import {
    errorsByIndex,
    parsePattern,
    refusalText,
    withAddedPattern,
    withoutPattern,
    withPattern,
} from "../../skipPatterns"
import type {
    BitbucketConfigView,
    CredentialSource,
    GithubConfigView,
    ProxyConfigView,
    RepositoryFileGroups,
    ReviewFileGroup,
    ReviewSkipPatterns,
    StoredCredentialSource,
} from "../../types"
import { prettifyError } from "../errors"
import { CommittedField } from "./CommittedField"
import { parseRefreshSeconds, REFRESH_SECONDS_MIN } from "../../settingsFields"
import {
    credentialSourceLabel,
    CredentialForm,
    CredentialInput,
    CredentialSources,
    LegacyCredentialPrompt,
} from "./CredentialForm"
import { IntegrationCard } from "./IntegrationCard"
import { SettingsRow } from "./SettingsRow"
import { DraftVisibilityRows, HiddenRepositoryRows } from "./RepositoryVisibilityRows"
import {
    useBitbucketConfig,
    useGithubConfig,
    type ProviderConfigState,
} from "./useProviderConfig"
import { useSettingSwitch } from "./useSettingSwitch"
import { Switch } from "./Switch"
import { usePrContentLoading } from "../../hooks/usePrContentLoading"
import { useDefaultFileFilter } from "../../hooks/useDefaultFileFilter"
import { FILE_FILTERS, normalizeFileFilter } from "../../pullRequestWorkspace"
import { proxyStatusText } from "../../proxySetting"

/// Where a BitBucket API token is created.
const BITBUCKET_TOKEN_URL = "https://id.atlassian.com/manage-profile/security/api-tokens"

/// Where a GitHub token is created: fine-grained (read-only, one owner) and
/// classic (every owner, but `repo` can write).
const GITHUB_FINE_GRAINED_TOKEN_URL = "https://github.com/settings/personal-access-tokens/new"
const GITHUB_CLASSIC_TOKEN_URL = "https://github.com/settings/tokens/new"

/// A URL rendered the way this host can safely offer it: a new-tab link in the
/// browser skin, selectable text on the desktop (which has no command that
/// opens an arbitrary URL). The host comes from the prop rather than a global,
/// so the same component tree renders either presentation in a test.
function SettingsUrl({ url, desktop }: { url: string; desktop: boolean }) {
    return desktop ? (
        <code className="settings-selectable">{url}</code>
    ) : (
        <a href={url} target="_blank" rel="noopener noreferrer">
            {url}
        </a>
    )
}

interface IntegrationsGroupProps {
    /// Whether this host renders the native credential editors. The browser
    /// keeps the switches, descriptions and non-secret settings but none of
    /// the credential state or mutation controls (`settings-view`: *Provider
    /// Credential Editing Is Desktop-Only*).
    desktop: boolean
}

/// Settings → Integrations (`settings-view`: *Opt-In Integration Cards
/// Collapse While Off*): every opt-in that reads something on your behalf.
/// Off, each is one row; on, it opens to show what it needs. A pull-request
/// card states no placement: its pull requests are rows of the workspace tree,
/// and nothing about where they appear is a setting. The review skip patterns
/// follow the pull-request cards while either is on, and nothing stands in for
/// them while both are off (`settings-view`: *Settings Are Organised Into
/// Groups*).
export function IntegrationsGroup({ desktop }: IntegrationsGroupProps) {
    // Read here rather than in each card, so the row after them follows a
    // switch flipped in either at once.
    const github = useGithubConfig()
    const bitbucket = useBitbucketConfig()
    const anyOn = github.config?.enabled === true || bitbucket.config?.enabled === true
    return (
        <>
            <section className="settings-section">
                <h3 className="settings-subheading">Pull requests</h3>
                <GithubCard provider={github} desktop={desktop} />
                <BitbucketCard provider={bitbucket} desktop={desktop} />
                <HiddenRepositoryRows />
                {anyOn && <><DraftVisibilityRows /><PrContentLoadingRows /><DefaultFileFilterRow /><SkipPatternsRow /><FileGroupsRow /></>}
            </section>
            <section className="settings-section">
                <h3 className="settings-subheading">Usage</h3>
                <QuotaCard
                    id="settings-claude-quota"
                    name="Claude usage quota"
                    description="A small gauge of your Claude usage — the 5-hour and weekly windows — in the sidebar footer. Reads your local Claude Code login (read-only) to query Anthropic's usage endpoint. Nothing is read or sent until you turn this on."
                    load={getClaudeQuotaEnabled}
                    save={setClaudeQuotaEnabled}
                />
                <QuotaCard
                    id="settings-chatgpt-quota"
                    name="ChatGPT usage quota"
                    description="A small gauge of your ChatGPT usage — the 5-hour and weekly windows — in the sidebar footer. Reads your local Codex CLI login (read-only) to query ChatGPT's usage endpoint. Nothing is read or sent until you turn this on."
                    load={getChatGptQuotaEnabled}
                    save={setChatGptQuotaEnabled}
                />
            </section>
            <section className="settings-section">
                <h3 className="settings-subheading">Network</h3>
                <ProxyRow />
            </section>
        </>
    )
}

/// The proxy setting (`outbound-https-trust`: *A Proxy Is Honoured Only on
/// Request*): one switch for every integration above, on both hosts, since
/// it only ever selects the proxy the serving machine's environment already
/// names. Its description ends with what that environment offers, so a switch
/// that can do nothing says so.
function ProxyRow() {
    const [environment, setEnvironment] = useState<ProxyConfigView | null>(null)
    const { value, flip, error } = useSettingSwitch(
        async () => {
            const config = await getProxyConfig()
            setEnvironment(config)
            return config.enabled
        },
        setUseEnvProxy,
        false,
    )
    return (
        <SettingsRow
            title="Use the environment's proxy"
            controlId="settings-use-env-proxy"
            description={
                <>
                    Send pull-request and usage requests through the proxy that HTTPS_PROXY,
                    ALL_PROXY or HTTP_PROXY names in SpecForge's environment, honouring NO_PROXY.
                    Off, an exported proxy is ignored, so a token never travels through one you
                    did not choose. Images embedded in descriptions and comments never use a
                    proxy.
                    {environment && (
                        <>
                            {" "}
                            <span id="settings-use-env-proxy-status">
                                {proxyStatusText(environment, value ?? environment.enabled)}
                            </span>
                        </>
                    )}
                </>
            }
            error={error}
            control={
                <Switch
                    id="settings-use-env-proxy"
                    checked={value ?? false}
                    disabled={value === null}
                    onChange={(next) => void flip(next)}
                />
            }
        />
    )
}

function PrContentLoadingRows() {
    const { preferences, error, saving, saveErrors, choose } = usePrContentLoading()
    return <>
        <SettingsRow
            title="Automatically show images"
            controlId="settings-auto-show-images"
            description="Show changed-image comparisons and supported images in PR descriptions and comments as you scroll. Embedded image hosts can learn when an image is read and the IP address of the machine running SpecForge. Embedded images are fetched without credentials; protected or unsupported images stay links. Changed-file previews use the configured provider API."
            error={saveErrors.autoShowImages ?? error}
            control={<Switch id="settings-auto-show-images"
                checked={preferences?.autoShowImages ?? false}
                disabled={!preferences || saving.autoShowImages}
                onChange={enabled => { void choose("autoShowImages", enabled) }} />}
        />
        <SettingsRow
            title="Automatically load large diffs"
            controlId="settings-auto-load-large-diffs"
            description="Load withheld file diffs as you scroll. Some loads use the provider API. Preview limits and rate limits still apply."
            error={saveErrors.autoLoadLargeDiffs ?? error}
            control={<Switch id="settings-auto-load-large-diffs"
                checked={preferences?.autoLoadLargeDiffs ?? false}
                disabled={!preferences || saving.autoLoadLargeDiffs}
                onChange={enabled => { void choose("autoLoadLargeDiffs", enabled) }} />}
        />
    </>
}

/// The filter a pull request's Files tab starts on (`settings-view`: *The
/// Default File Filter Row*): a choice that persists on change, unavailable
/// until the stored value is read, showing the pick while it saves and the
/// stored value again if the save fails.
function DefaultFileFilterRow() {
    const { shown, saving, error, saveError, choose } = useDefaultFileFilter()
    return (
        <SettingsRow
            title="Default file filter"
            controlId="settings-default-file-filter"
            description="Which files a pull request's Files tab lists when it opens. Picking another filter there changes that pull request only."
            error={saveError ?? error}
            control={
                <select
                    id="settings-default-file-filter"
                    className="settings-text-input"
                    value={shown ?? "all"}
                    disabled={shown === null || saving}
                    onChange={(event) => { void choose(normalizeFileFilter(event.currentTarget.value)) }}
                >
                    {FILE_FILTERS.map((filter) => (
                        <option key={filter.value} value={filter.value}>{filter.label}</option>
                    ))}
                </select>
            }
        />
    )
}

/// A switch for a card whose writes go through the provider configuration
/// rather than through `useSettingSwitch`: optimistic, and a failure puts the
/// stored value back and reports on the card.
function useProviderSwitch<C extends { enabled: boolean }>(
    config: C | null,
    setConfig: (update: (c: C | null) => C | null) => void,
    save: (next: boolean) => Promise<void>,
) {
    const [error, setError] = useState<string | null>(null)
    const toggle = async (next: boolean) => {
        if (!config) { return }
        setError(null)
        setConfig((c) => (c ? { ...c, enabled: next } : c))
        try {
            await save(next)
        } catch (err) {
            setConfig((c) => (c ? { ...c, enabled: !next } : c))
            setError(`Couldn't save this setting — ${prettifyError(err)}`)
        }
    }
    return { toggle, error }
}

/// Removing a credential left behind by an integration that is off — without
/// turning it on, which would start polling with that very credential. `clear`
/// goes through the provider configuration's transaction, so a failure re-reads
/// the stored state before the error is reported (`settings-view`: *Settings
/// Persist by One Rule*).
function useRemoveStoredCredential(clear: () => Promise<unknown>) {
    const [busy, setBusy] = useState(false)
    const [error, setError] = useState<string | null>(null)
    const run = async () => {
        setBusy(true)
        setError(null)
        try {
            await clear()
        } catch (err) {
            setError(`Couldn't remove the token — ${prettifyError(err)}`)
        } finally {
            setBusy(false)
        }
    }
    return { run, busy, error }
}

/// What a native card says about a stored credential without naming its value.
/// An environment override is called out separately, so clearing the stored
/// entry never reads as clearing the environment.
function storedCredentialLabel(
    credential: string,
    active: CredentialSource,
    stored: StoredCredentialSource,
): string {
    const where = credentialSourceLabel(stored)
    if (active === "environment") {
        return `The environment supplies the active credential; a ${credential} is also stored in ${where}. Removing it leaves the environment credential in use.`
    }
    return `A ${credential} is still stored in ${where}.`
}

/// How often one pull-request integration refreshes (`settings-view`: *Each
/// Pull-Request Card Sets Its Own Refresh Interval*). A numeric field that
/// persists by the one rule, on both hosts, since an interval is no
/// credential. Each card holds its own: the two providers' intervals are
/// separate settings, and writing one never touches the other.
function RefreshIntervalRow({
    id,
    host,
    stored,
    save,
    onSaved,
}: {
    id: string
    /// The API host the description names.
    host: string
    stored: number
    save: (secs: number) => Promise<void>
    onSaved: (secs: number) => void
}) {
    return (
        <SettingsRow
            title="Refresh interval (seconds)"
            controlId={id}
            layout="stacked"
            description={
                <>
                    How often the list is read from <code>{host}</code>, from {REFRESH_SECONDS_MIN}{" "}
                    seconds to a day. A rate limit can make a refresh wait longer.
                </>
            }
            control={
                <CommittedField
                    id={id}
                    stored={stored}
                    format={String}
                    parse={parseRefreshSeconds}
                    numeric
                    onCommit={async (secs) => {
                        await save(secs)
                        onSaved(secs)
                    }}
                />
            }
        />
    )
}

/// GitHub pull requests: the opt-in switch, the write-only token and its
/// instructions (`github-pull-requests`: *The GitHub Token Is Stored
/// Write-Only*). The token field is never pre-filled — no command returns the
/// token — and the configuration says only whether one is set. The credential
/// editor and its source state render only on the desktop; the browser keeps
/// the switch, the description and the refresh interval (`settings-view`:
/// *Provider Credential Editing Is Desktop-Only*).
function GithubCard({
    provider,
    desktop,
}: {
    provider: ProviderConfigState<GithubConfigView>
    desktop: boolean
}) {
    const { config, setConfig, loadFailed, transact } = provider
    const [tokenDraft, setTokenDraft] = useState("")
    const [saving, setSaving] = useState(false)
    const [message, setMessage] = useState<{ text: string; failed: boolean } | null>(null)
    const { toggle, error } = useProviderSwitch(config, setConfig, setGithubEnabled)
    const removal = useRemoveStoredCredential(() => transact(() => setGithubToken("")))

    if (!config) {
        return (
            <section className="integration-card">
                <p className="settings-empty">
                    {loadFailed ? "Could not load the GitHub settings." : "Loading…"}
                </p>
            </section>
        )
    }

    const saveToken = async () => {
        setSaving(true)
        setMessage(null)
        try {
            // The write and the re-read form one transaction: a failed save
            // also re-reads, so the card returns to the stored source state
            // instead of keeping the attempted one.
            const next = await transact(() => setGithubToken(tokenDraft.trim()))
            setTokenDraft("")
            setMessage({
                text: next.storedSource !== "none"
                    ? "Saved. The next refresh uses this token."
                    : "Saved. No token is stored.",
                failed: false,
            })
        } catch (err) {
            setMessage({ text: `Could not save: ${prettifyError(err)}`, failed: true })
        } finally {
            setSaving(false)
        }
    }

    return (
        <IntegrationCard
            id="settings-github"
            name="GitHub pull requests"
            description={
                <>
                    Your open GitHub pull requests, and those awaiting your review, in the workspace
                    tree beside your changes — with their checks, conflicts and unresolved conversations. Opening a
                    pull request reads its files, conversation and checks. Nothing is read or sent
                    until you turn this on, and the token is only ever sent to{" "}
                    <code>api.github.com</code>. Review actions — comments, replies, approvals and
                    requests for changes — are sent only from the desktop app, after you confirm them.
                </>
            }
            enabled={config.enabled}
            onToggle={(next) => void toggle(next)}
            error={error}
            storedCredential={
                desktop && config.storedSource !== "none"
                    ? {
                          label: storedCredentialLabel(
                              "GitHub token",
                              config.activeSource,
                              config.storedSource,
                          ),
                          onRemove: () => void removal.run(),
                          busy: removal.busy,
                          error: removal.error,
                      }
                    : null
            }
        >
            {!desktop ? (
                !config.credentialAvailable && (
                    <p className="settings-help">
                        Credentials are managed in the desktop app. Save a GitHub token
                        there to list your pull requests; this browser tab cannot set or
                        clear one.
                    </p>
                )
            ) : (
                <>
                    <CredentialSources
                        active={config.activeSource}
                        stored={config.storedSource}
                    />
                    {config.activeSource === "legacy" && (
                        <LegacyCredentialPrompt credential="GitHub token" />
                    )}
                    <CredentialForm
                        note="Saving with the field empty removes the stored token."
                        saveLabel="Save token"
                        saving={saving}
                        onSave={() => void saveToken()}
                        message={message}
                    >
                        <CredentialInput
                            id="settings-github-token"
                            label="Token"
                            secret
                            value={tokenDraft}
                            onChange={setTokenDraft}
                            placeholder={
                                config.storedSource !== "none"
                                    ? "Token set — enter a new one to replace it"
                                    : "Paste a GitHub token"
                            }
                            onEnter={() => void saveToken()}
                        />
                    </CredentialForm>
                    {/* Open while no token is stored — the instructions are what
                        the reader needs next — and folded away once one is. */}
                    <details
                        className="settings-disclosure"
                        open={!config.credentialAvailable}
                    >
                        <summary>How to create a token</summary>
                        <p className="settings-help">
                            A <strong>fine-grained</strong> token sees only the one account
                            or organisation it was created for. Grant it read access to{" "}
                            <strong>Pull requests</strong>, <strong>Checks</strong> and{" "}
                            <strong>Commit statuses</strong> to power the list and viewer,
                            and read/write access to <strong>Pull requests</strong> to
                            submit reviews:{" "}
                            <SettingsUrl
                                url={GITHUB_FINE_GRAINED_TOKEN_URL}
                                desktop={desktop}
                            />
                            . A <strong>classic</strong> token sees every organisation you
                            belong to and needs the <code>repo</code> scope for private
                            repositories; that scope permits the bounded review writes
                            SpecForge performs after you confirm them (add{" "}
                            <code>read:org</code> for team review requests):{" "}
                            <SettingsUrl url={GITHUB_CLASSIC_TOKEN_URL} desktop={desktop} />
                            . A read-only token can still power the list and viewer, but
                            not review actions. Either kind must be authorised for each
                            organisation that enforces single sign-on.
                        </p>
                        <p className="settings-help">
                            Already signed in with the GitHub CLI?{" "}
                            <code className="settings-selectable">gh auth token</code>{" "}
                            prints the token it holds, ready to paste here. A{" "}
                            <code>GH_TOKEN</code> or <code>GITHUB_TOKEN</code> environment
                            variable, when set, takes precedence over the stored token.
                        </p>
                    </details>
                </>
            )}
            <RefreshIntervalRow
                id="settings-github-refresh"
                host="api.github.com"
                stored={config.refreshSecs}
                save={setGithubRefreshSecs}
                onSaved={(refreshSecs) => setConfig((c) => (c ? { ...c, refreshSecs } : c))}
            />
        </IntegrationCard>
    )
}

/// BitBucket pull requests: the opt-in switch, the write-only credential pair
/// and its instructions (`bitbucket-pull-requests`: *Credentials Are Stored
/// Write-Only*). The token field is never pre-filled and shows only whether
/// one is set. The credential editor and its source state render only on the
/// desktop; the browser keeps the switch, the description and the refresh
/// interval.
function BitbucketCard({
    provider,
    desktop,
}: {
    provider: ProviderConfigState<BitbucketConfigView>
    desktop: boolean
}) {
    const { config, setConfig, loadFailed, transact } = provider
    const [usernameDraft, setUsernameDraft] = useState("")
    const [tokenDraft, setTokenDraft] = useState("")
    const [saving, setSaving] = useState(false)
    const [message, setMessage] = useState<{ text: string; failed: boolean } | null>(null)
    const { toggle, error } = useProviderSwitch(config, setConfig, setBitbucketEnabled)
    // Clearing the token keeps the username — the specified "Clearing the
    // token" behaviour.
    const removal = useRemoveStoredCredential(() =>
        transact(() => setBitbucketCredentials("", "")),
    )

    if (!config) {
        return (
            <section className="integration-card">
                <p className="settings-empty">
                    {loadFailed ? "Could not load the BitBucket settings." : "Loading…"}
                </p>
            </section>
        )
    }

    const saveCredentials = async () => {
        setSaving(true)
        setMessage(null)
        try {
            // As with GitHub: a failed write re-reads the stored pair before
            // the failure is reported.
            const next = await transact(() =>
                setBitbucketCredentials(usernameDraft.trim(), tokenDraft),
            )
            setUsernameDraft("")
            setTokenDraft("")
            setMessage({
                text: next.storedSource !== "none"
                    ? "Saved. The next refresh uses these credentials."
                    : "Saved. No token is stored.",
                failed: false,
            })
        } catch (err) {
            setMessage({ text: `Could not save: ${prettifyError(err)}`, failed: true })
        } finally {
            setSaving(false)
        }
    }

    return (
        <IntegrationCard
            id="settings-bitbucket"
            name="BitBucket pull requests"
            description={
                <>
                    The open pull requests you authored, across every BitBucket workspace you belong
                    to, in the workspace tree beside your changes. Opening a pull request reads its files,
                    conversation and checks. Nothing is read or sent until you turn this on, and the
                    token is only ever sent to <code>api.bitbucket.org</code>. Review actions —
                    comments, replies, approvals and change requests — are sent only from the desktop
                    app, after you confirm them.
                </>
            }
            enabled={config.enabled}
            onToggle={(next) => void toggle(next)}
            error={error}
            storedCredential={
                desktop && config.storedSource !== "none"
                    ? {
                          label: storedCredentialLabel(
                              "BitBucket credential pair",
                              config.activeSource,
                              config.storedSource,
                          ),
                          onRemove: () => void removal.run(),
                          busy: removal.busy,
                          error: removal.error,
                      }
                    : null
            }
        >
            {!desktop ? (
                !config.credentialAvailable && (
                    <p className="settings-help">
                        Credentials are managed in the desktop app. Save a BitBucket
                        username and API token there to list your pull requests; this
                        browser tab cannot set or clear them.
                    </p>
                )
            ) : (
                <>
                    <CredentialSources
                        active={config.activeSource}
                        stored={config.storedSource}
                    />
                    {config.activeSource === "legacy" && (
                        <LegacyCredentialPrompt credential="BitBucket credential pair" />
                    )}
                    <CredentialForm
                        note={
                            <>
                                Saving replaces both. Saving with the token field empty
                                removes the stored token.
                            </>
                        }
                        saveLabel="Save credentials"
                        saving={saving}
                        onSave={() => void saveCredentials()}
                        message={message}
                    >
                        <CredentialInput
                            id="settings-bitbucket-username"
                            label="Username or email"
                            value={usernameDraft}
                            onChange={setUsernameDraft}
                            placeholder="you@example.com"
                        />
                        <CredentialInput
                            id="settings-bitbucket-token"
                            label="API token"
                            secret
                            value={tokenDraft}
                            onChange={setTokenDraft}
                            placeholder={
                                config.storedSource !== "none"
                                    ? "Token set — enter a new one to replace it"
                                    : "Paste a BitBucket API token"
                            }
                            onEnter={() => void saveCredentials()}
                        />
                    </CredentialForm>
                    <details
                        className="settings-disclosure"
                        open={!config.credentialAvailable}
                    >
                        <summary>How to create a token</summary>
                        <p className="settings-help">
                            BitBucket Cloud needs its own API token — a Jira or Confluence
                            API token is not accepted. Create one with read access to{" "}
                            <strong>Account</strong>, <strong>Workspace membership</strong>,{" "}
                            <strong>Pull requests</strong> and <strong>Repositories</strong>{" "}
                            (choose BitBucket when asked which app) at{" "}
                            <SettingsUrl url={BITBUCKET_TOKEN_URL} desktop={desktop} />,
                            and pair it with your Atlassian account email or BitBucket
                            username. Repository read is what lets an opened pull request
                            show its changed files.
                        </p>
                        <p className="settings-help">
                            Add the <strong>Pull requests</strong> write scope for
                            comments, replies, approvals and change requests. A read-only
                            token still powers the list and viewer, but not review
                            actions. Your own pull requests offer <strong>Comment</strong>{" "}
                            only; pull requests awaiting your review also offer{" "}
                            <strong>Approve</strong> and <strong>Request changes</strong>.
                        </p>
                    </details>
                </>
            )}
            <RefreshIntervalRow
                id="settings-bitbucket-refresh"
                host="api.bitbucket.org"
                stored={config.refreshSecs}
                save={setBitbucketRefreshSecs}
                onSaved={(refreshSecs) => setConfig((c) => (c ? { ...c, refreshSecs } : c))}
            />
        </IntegrationCard>
    )
}

const SKIP_PATTERNS_TITLE_ID = "settings-skip-patterns-title"

/// What the row says the patterns do (`pull-request-viewer`: *Review Skip
/// Patterns*, In Settings).
const SKIP_PATTERNS_DESCRIPTION = (
    <p>
        Files whose path matches a pattern are collapsed in a pull request and left out of its
        viewed count, until you choose to review them. A pattern without <code>/</code> matches
        the file's name wherever it is, and one with <code>/</code> the whole path from the
        repository root; <code>/…/</code> is a regular expression, searched in the path.
    </p>
)

/// The review skip patterns, "Skip in review" (`pull-request-viewer`: *Review
/// Skip Patterns*): one field per pattern, each with a control that removes
/// it, then an empty field that adds one. The list starts empty, and while it
/// is, the add field alone is shown, its placeholder suggesting a pattern.
/// Every field persists by the one rule (`settings-view`: *Settings Persist by
/// One Rule*), and each commit and removal stores the whole list. A refused
/// list stores nothing and is reported on the field that sent it; a pattern a
/// hand-edited settings file holds that a list would not be accepted with is
/// reported on its own field. A change made in another window arrives as
/// `review-skip-patterns-changed`, and shows here without the view being
/// reopened.
function SkipPatternsRow() {
    const [skip, setSkip] = useState<ReviewSkipPatterns | null>(null)
    const [loadFailed, setLoadFailed] = useState(false)
    // Why the last Remove did not take, on the place of the pattern the
    // reader removed.
    const [failure, setFailure] = useState<{ at: number; text: string } | null>(null)
    const [busy, setBusy] = useState(false)
    // A new add field after each pattern added, so it starts empty again.
    const [added, setAdded] = useState(0)

    useEffect(() => {
        let cancelled = false
        getReviewSkipPatterns()
            .then((read) => {
                if (!cancelled) { setSkip(read) }
            })
            .catch(() => {
                if (!cancelled) { setLoadFailed(true) }
            })
        let unlisten: (() => void) | undefined
        void onReviewSkipPatternsChanged((payload) => {
            // An unparseable SSE frame arrives as `undefined`. A list just
            // stored was accepted, so none of its patterns is in error.
            if (!cancelled && payload) { setSkip({ ...payload, errors: [] }) }
        }).then((u) => {
            if (cancelled) { u() }
            else { unlisten = u }
        })
        return () => {
            cancelled = true
            unlisten?.()
        }
    }, [])

    if (!skip) {
        return (
            <SettingsRow
                title="Skip in review"
                description={SKIP_PATTERNS_DESCRIPTION}
                layout="stacked"
                control={
                    <p className="settings-empty">
                        {loadFailed ? "Could not load the skip patterns." : "Loading…"}
                    </p>
                }
            />
        )
    }

    const { patterns } = skip
    const storedErrors = errorsByIndex(skip.errors)

    // Stores `next`, the empty list included, and shows the list now stored;
    // a refusal comes back as what the field at `index` says, or with a null
    // `index` as what a removal says, which sends no pattern of its own.
    const store = async (next: string[], index: number | null): Promise<string | null> => {
        const outcome = await setReviewSkipPatterns(next)
        if (outcome.kind === "refused") { return refusalText(outcome.refused, index) }
        setSkip({ patterns: outcome.patterns, errors: [] })
        return null
    }

    // Remove persists when activated, and reports on its own pattern's place.
    const activate = async (next: string[], at: number, failed: string) => {
        setBusy(true)
        setFailure(null)
        try {
            const refusal = await store(next, null)
            if (refusal !== null) { setFailure({ at, text: `${failed} — ${refusal}` }) }
        } catch (err) {
            setFailure({ at, text: `${failed} — ${prettifyError(err)}` })
        } finally {
            setBusy(false)
        }
    }

    const reported = (text: string) => (
        <p className="settings-error settings-row-error" role="alert">
            {text}
        </p>
    )

    return (
        <SettingsRow
            title="Skip in review"
            titleId={SKIP_PATTERNS_TITLE_ID}
            description={SKIP_PATTERNS_DESCRIPTION}
            layout="stacked"
            control={
                <div className="skip-patterns" role="group" aria-labelledby={SKIP_PATTERNS_TITLE_ID}>
                    {patterns.length > 0 && (
                        <ul className="skip-patterns-list">
                            {patterns.map((pattern, index) => (
                                <li key={index} className="skip-patterns-item">
                                    <div className="skip-patterns-field">
                                        <CommittedField
                                            id={`settings-skip-pattern-${index}`}
                                            stored={pattern}
                                            format={(value) => value}
                                            parse={parsePattern}
                                            ariaLabel={`Skip pattern ${index + 1}`}
                                            onCommit={async (value) => {
                                                setFailure(null)
                                                const refusal = await store(
                                                    withPattern(patterns, index, value),
                                                    value === "" ? null : index,
                                                )
                                                if (refusal !== null) { throw refusal }
                                            }}
                                        />
                                        <button
                                            type="button"
                                            className="btn-remove"
                                            aria-label={`Remove ${pattern}`}
                                            disabled={busy}
                                            onClick={() =>
                                                void activate(
                                                    withoutPattern(patterns, index),
                                                    index,
                                                    "Couldn't remove it",
                                                )
                                            }
                                        >
                                            Remove
                                        </button>
                                    </div>
                                    {storedErrors.has(index) &&
                                        reported(`Left out of matching: ${storedErrors.get(index)}`)}
                                    {failure && failure.at === index && reported(failure.text)}
                                </li>
                            ))}
                        </ul>
                    )}
                    <CommittedField
                        key={added}
                        id="settings-skip-pattern-add"
                        stored=""
                        format={(value) => value}
                        parse={parsePattern}
                        placeholder="Add a pattern, such as **/tests/**"
                        ariaLabel="Add a skip pattern"
                        onCommit={async (value) => {
                            setFailure(null)
                            const refusal = await store(
                                withAddedPattern(patterns, value),
                                patterns.length,
                            )
                            if (refusal !== null) { throw refusal }
                            setAdded((n) => n + 1)
                        }}
                    />
                </div>
            }
        />
    )
}

const FILE_GROUPS_TITLE_ID = "settings-file-groups-title"

const FILE_GROUPS_DESCRIPTION = (
    <p>
        Per repository: files whose path matches a group's pattern are listed under that
        group's name in the file tree of that repository's pull requests, after the other
        files, and stepped through after them. A file belongs to the first group that matches
        it. Grouping changes nothing about what counts as reviewed. Patterns are written as
        for <em>Skip in review</em>.
    </p>
)

/// The review file groups, "Group in review" (`pull-request-viewer`: *Review
/// File Groups*): a block per repository that has groups, and a choice that
/// adds one for a repository of a listed pull request. A repository added
/// here is stored with its first group; one left with no groups keeps its
/// block until the view goes. A change made in another window arrives as
/// `review-file-groups-changed`.
function FileGroupsRow() {
    const [held, setHeld] = useState<RepositoryFileGroups[] | null>(null)
    const [loadFailed, setLoadFailed] = useState(false)
    // The repositories of the listed pull requests, to offer.
    const [listed, setListed] = useState<string[]>([])

    useEffect(() => {
        let cancelled = false
        getReviewFileGroups()
            .then((read) => {
                if (!cancelled) { setHeld(read.repositories) }
            })
            .catch(() => {
                if (!cancelled) { setLoadFailed(true) }
            })
        // Best-effort: a provider that is off, or a read that fails, offers
        // none of its repositories.
        void Promise.allSettled([getGithubPullRequests(), getBitbucketPullRequests()]).then(([github, bitbucket]) => {
            if (cancelled) { return }
            const rows = [
                ...(github.status === "fulfilled"
                    ? [...(github.value?.authored ?? []), ...(github.value?.reviewRequested ?? [])]
                        .map((row) => repositoryKey("github", row.repoFullName))
                    : []),
                ...(bitbucket.status === "fulfilled"
                    ? [...(bitbucket.value?.pullRequests ?? []), ...(bitbucket.value?.reviewRequested ?? [])]
                        .map((row) => repositoryKey("bitbucket", row.repoFullName))
                    : []),
            ]
            setListed(rows)
        })
        let unlisten: (() => void) | undefined
        void onReviewFileGroupsChanged((payload) => {
            // An unparseable SSE frame arrives as `undefined`.
            if (!cancelled && payload) {
                setHeld((now) => now && withRepositoryGroups(now, payload.repository, payload.groups))
            }
        }).then((u) => {
            if (cancelled) { u() }
            else { unlisten = u }
        })
        return () => {
            cancelled = true
            unlisten?.()
        }
    }, [])

    if (!held) {
        return (
            <SettingsRow
                title="Group in review"
                description={FILE_GROUPS_DESCRIPTION}
                layout="stacked"
                control={
                    <p className="settings-empty">
                        {loadFailed ? "Could not load the file groups." : "Loading…"}
                    </p>
                }
            />
        )
    }

    const offered = offeredRepositories(listed, held)

    return (
        <SettingsRow
            title="Group in review"
            titleId={FILE_GROUPS_TITLE_ID}
            description={FILE_GROUPS_DESCRIPTION}
            layout="stacked"
            control={
                <div className="file-groups-repositories" role="group" aria-labelledby={FILE_GROUPS_TITLE_ID}>
                    {held.map((entry, r) => (
                        <RepositoryGroups
                            key={entry.repository.toLowerCase()}
                            index={r}
                            entry={entry}
                            onStored={(groups) =>
                                setHeld((now) => now && withRepositoryGroups(now, entry.repository, groups))}
                        />
                    ))}
                    {offered.length > 0 ? (
                        <label className="file-groups-add-repository">
                            <span className="sr-only">Add groups for a repository</span>
                            <select
                                id="settings-file-groups-add-repository"
                                className="settings-text-input"
                                value=""
                                onChange={(event) => {
                                    const repository = event.currentTarget.value
                                    if (repository !== "") {
                                        setHeld((now) => now && [...now, { repository, groups: [], errors: [] }])
                                    }
                                }}
                            >
                                <option value="">Add groups for a repository…</option>
                                {offered.map((repository) => (
                                    <option key={repository} value={repository}>{repositoryLabel(repository)}</option>
                                ))}
                            </select>
                        </label>
                    ) : held.length === 0 && (
                        <p className="settings-empty">
                            Repositories are offered here once a pull request of theirs is listed.
                        </p>
                    )}
                </div>
            }
        />
    )
}

/// One repository's groups: per group a name field, controls that move the
/// group one place up or down while there is more than one, and a control
/// that removes it, its patterns edited as the skip patterns are, then an
/// empty field that adds a group. Every field persists by the one rule, each
/// commit, move and removal stores the repository's whole list, and a refused
/// list stores nothing and is reported on the field that sent it.
function RepositoryGroups({
    index: r,
    entry,
    onStored,
}: {
    index: number
    entry: RepositoryFileGroups
    onStored: (groups: ReviewFileGroup[]) => void
}) {
    // Why the last Remove did not take, on the place of what was removed.
    const [failure, setFailure] = useState<{ at: string; text: string } | null>(null)
    const [busy, setBusy] = useState(false)
    // New add fields after each addition, so they start empty again.
    const [added, setAdded] = useState(0)
    const { repository, groups, errors } = entry
    // The move controls, by `place:direction`, and the one to focus once the
    // list of a move is shown: the moved group's, so it can be moved again.
    const moveButtons = useRef(new Map<string, HTMLButtonElement>())
    const focusAfterMove = useRef<{ place: number; direction: MoveDirection } | null>(null)
    // What the last move did, for a screen reader.
    const [announced, setAnnounced] = useState("")
    const titleId = `settings-file-groups-${r}-title`

    // Stores `next` and shows the list now stored; a refusal comes back as
    // what the field at `group` and `pattern` says, or with a null `group`
    // as what a removal says.
    const store = async (
        next: ReviewFileGroup[],
        group: number | null,
        pattern: number | null,
    ): Promise<string | null> => {
        const outcome = await setReviewFileGroups(repository, next)
        if (outcome.kind === "refused") { return groupRefusalText(outcome.refused, group, pattern) }
        onStored(outcome.groups)
        return null
    }

    const commit = async (next: ReviewFileGroup[], group: number | null, pattern: number | null) => {
        setFailure(null)
        const refusal = await store(next, group, pattern)
        if (refusal !== null) { throw refusal }
    }

    const remove = async (next: ReviewFileGroup[], at: string) => {
        setBusy(true)
        setFailure(null)
        try {
            const refusal = await store(next, null, null)
            if (refusal !== null) { setFailure({ at, text: `Couldn't remove it — ${refusal}` }) }
        } catch (err) {
            setFailure({ at, text: `Couldn't remove it — ${prettifyError(err)}` })
        } finally {
            setBusy(false)
        }
    }

    const reported = (text: string) => (
        <p className="settings-error settings-row-error" role="alert">
            {text}
        </p>
    )
    const move = async (g: number, direction: MoveDirection) => {
        const to = movedPlace(groups.length, g, direction)
        const name = groups[g]?.name ?? ""
        if (to === g) { return }
        setBusy(true)
        setFailure(null)
        setAnnounced("")
        let place = g
        try {
            const refusal = await store(withMovedGroup(groups, g, direction), null, null)
            if (refusal === null) {
                place = to
                setAnnounced(`${name} moved to place ${to + 1} of ${groups.length}`)
            } else {
                setFailure({ at: `${g}`, text: `Couldn't move it — ${refusal}` })
            }
        } catch (err) {
            setFailure({ at: `${g}`, text: `Couldn't move it — ${prettifyError(err)}` })
        } finally {
            focusAfterMove.current = { place, direction }
            setBusy(false)
        }
    }

    // A move's control is disabled while its list is stored, which drops the
    // focus it had. Once the controls are live again, focus the moved group's:
    // the same direction, or the other when it has reached that end.
    useEffect(() => {
        const pending = focusAfterMove.current
        if (busy || pending === null) { return }
        focusAfterMove.current = null
        const { place, direction } = pending
        const atEnd = movedPlace(groups.length, place, direction) === place
        const other: MoveDirection = direction === "up" ? "down" : "up"
        moveButtons.current.get(`${place}:${atEnd ? other : direction}`)?.focus()
    }, [busy, groups])

    const moveControl = (g: number, name: string, direction: MoveDirection) => (
        <button
            type="button"
            className="btn-move"
            ref={(button) => {
                if (button) { moveButtons.current.set(`${g}:${direction}`, button) }
                else { moveButtons.current.delete(`${g}:${direction}`) }
            }}
            aria-label={`Move group ${name} ${direction}`}
            title={`Move ${direction}`}
            disabled={busy || movedPlace(groups.length, g, direction) === g}
            onClick={() => void move(g, direction)}
        >
            <span aria-hidden="true">{direction === "up" ? "↑" : "↓"}</span>
        </button>
    )

    const leftOut = (group: number, pattern: number | null) => {
        const reason = groupErrorAt(errors, group, pattern)
        return reason === undefined ? null : reported(`Left out of grouping: ${reason}`)
    }

    return (
        <div className="skip-patterns file-groups" role="group" aria-labelledby={titleId}>
            <h4 className="file-groups-repository" id={titleId}>{repositoryLabel(repository)}</h4>
            {groups.length > 0 && (
                <ul className="skip-patterns-list">
                    {groups.map((group, g) => (
                        <li key={g} className="skip-patterns-item file-groups-item">
                            <div className="skip-patterns-field file-groups-name">
                                <CommittedField
                                    id={`settings-file-group-${r}-${g}`}
                                    stored={group.name}
                                    format={(value) => value}
                                    parse={parsePattern}
                                    ariaLabel={`Group ${g + 1} name`}
                                    onCommit={(value) =>
                                        commit(withGroupName(groups, g, value), value === "" ? null : g, null)}
                                />
                                {groups.length > 1 && moveControl(g, group.name, "up")}
                                {groups.length > 1 && moveControl(g, group.name, "down")}
                                <button
                                    type="button"
                                    className="btn-remove"
                                    aria-label={`Remove group ${group.name}`}
                                    disabled={busy}
                                    onClick={() => void remove(withoutGroup(groups, g), `${g}`)}
                                >
                                    Remove
                                </button>
                            </div>
                            {leftOut(g, null)}
                            {failure && failure.at === `${g}` && reported(failure.text)}
                            <ul className="skip-patterns-list file-groups-patterns">
                                {group.patterns.map((pattern, p) => (
                                    <li key={p} className="skip-patterns-item">
                                        <div className="skip-patterns-field">
                                            <CommittedField
                                                id={`settings-file-group-${r}-${g}-pattern-${p}`}
                                                stored={pattern}
                                                format={(value) => value}
                                                parse={parsePattern}
                                                ariaLabel={`${group.name} pattern ${p + 1}`}
                                                onCommit={(value) => commit(
                                                    withGroupPatterns(groups, g, withPattern(group.patterns, p, value)),
                                                    value === "" ? null : g,
                                                    value === "" ? null : p,
                                                )}
                                            />
                                            <button
                                                type="button"
                                                className="btn-remove"
                                                aria-label={`Remove ${pattern} from ${group.name}`}
                                                disabled={busy}
                                                onClick={() => void remove(
                                                    withGroupPatterns(groups, g, withoutPattern(group.patterns, p)),
                                                    `${g}:${p}`,
                                                )}
                                            >
                                                Remove
                                            </button>
                                        </div>
                                        {leftOut(g, p)}
                                        {failure && failure.at === `${g}:${p}` && reported(failure.text)}
                                    </li>
                                ))}
                                <li className="skip-patterns-item">
                                    <CommittedField
                                        key={added}
                                        id={`settings-file-group-${r}-${g}-pattern-add`}
                                        stored=""
                                        format={(value) => value}
                                        parse={parsePattern}
                                        placeholder="Add a pattern, such as **/tests/**"
                                        ariaLabel={`Add a pattern to ${group.name}`}
                                        onCommit={async (value) => {
                                            await commit(
                                                withGroupPatterns(groups, g, withAddedPattern(group.patterns, value)),
                                                g,
                                                group.patterns.length,
                                            )
                                            setAdded((n) => n + 1)
                                        }}
                                    />
                                </li>
                            </ul>
                        </li>
                    ))}
                </ul>
            )}
            <CommittedField
                key={added}
                id={`settings-file-group-${r}-add`}
                stored=""
                format={(value) => value}
                parse={parsePattern}
                placeholder="Add a group, such as Tests"
                ariaLabel={`Add a file group for ${repositoryLabel(repository)}`}
                onCommit={async (value) => {
                    await commit(withAddedGroup(groups, value), groups.length, null)
                    setAdded((n) => n + 1)
                }}
            />
            <p className="sr-only" role="status">{announced}</p>
        </div>
    )
}

/// A usage-quota opt-in: no credential in Settings — it reads the local CLI
/// login — so its card is the header row whether on or off.
function QuotaCard({
    id,
    name,
    description,
    load,
    save,
}: {
    id: string
    name: string
    description: string
    load: () => Promise<boolean>
    save: (next: boolean) => Promise<void>
}) {
    const { value, flip, error } = useSettingSwitch(load, save, false)
    return (
        <IntegrationCard
            id={id}
            name={name}
            description={description}
            enabled={value}
            onToggle={(next) => void flip(next)}
            error={error}
        />
    )
}
