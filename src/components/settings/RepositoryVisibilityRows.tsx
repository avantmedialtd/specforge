import { useEffect, useState } from "react"
import {
    getDraftVisibility,
    getHiddenPullRequestRepositories,
    onBitbucketPullRequestsUpdated,
    onGithubPullRequestsUpdated,
    setDraftVisibility,
    setPullRequestRepositoryVisibility,
} from "../../api"
import { repositoryLabel } from "../../fileGroups"
import { SettingsRow } from "./SettingsRow"
import { Switch } from "./Switch"

function useRepositoryRows<T>(load: () => Promise<T>, failure: string) {
    const [rows, setRows] = useState<T | null>(null)
    const [error, setError] = useState<string | null>(null)

    useEffect(() => {
        let revision = 0
        let mounted = true
        const refresh = async () => {
            const request = ++revision
            try {
                const result = await load()
                if (mounted && request === revision) {
                    setRows(result)
                    setError(null)
                }
            } catch {
                if (mounted && request === revision) { setError(failure) }
            }
        }
        const onUpdate = () => { void refresh() }
        const listeners = [onGithubPullRequestsUpdated(onUpdate), onBitbucketPullRequestsUpdated(onUpdate)]
        void Promise.allSettled(listeners).then(() => { if (mounted) { void refresh() } })
        return () => {
            mounted = false
            for (const listener of listeners) { void listener.then(off => off()).catch(() => {}) }
        }
    }, [load, failure])
    return { rows, error }
}

export function HiddenRepositoryRows() {
    const { rows, error } = useRepositoryRows(getHiddenPullRequestRepositories, "Could not load hidden repositories.")
    if (!rows?.length && !error) { return null }
    return <>
        <SettingsRow title="Hidden repositories" error={error} control={null}
            description="SpecForge skips these repositories when fetching pull requests. Restored repositories return on the next refresh." />
        {rows?.map(repository => <RestoreRepository key={repository} repository={repository} />)}
    </>
}

function RestoreRepository({ repository }: { repository: string }) {
    const [saving, setSaving] = useState(false)
    const [error, setError] = useState<string | null>(null)
    const label = repositoryLabel(repository)
    async function restore() {
        setSaving(true)
        setError(null)
        try {
            await setPullRequestRepositoryVisibility(repository, true)
        } catch {
            setError("Could not restore this repository.")
        } finally {
            setSaving(false)
        }
    }
    return <SettingsRow title={label} error={error} control={
        <button type="button" className="btn-secondary" disabled={saving}
            aria-label={`Restore ${label}`} onClick={() => { void restore() }}>
            Restore
        </button>
    } />
}

export function DraftVisibilityRows() {
    const { rows, error } = useRepositoryRows(getDraftVisibility, "Could not load draft visibility.")
    return <>
        <SettingsRow title="Show draft pull requests" error={error}
            control={rows && Object.keys(rows).length === 0 ? "No repositories with listed pull requests." : null}
            description="Drafts are shown by default. Choose which repositories include them." />
        {Object.entries(rows ?? {}).map(([repository, visible]) =>
            <RepositorySwitch key={repository} repository={repository} visible={visible} />)}
    </>
}

function RepositorySwitch({ repository, visible }: { repository: string; visible: boolean }) {
    const [pending, setPending] = useState<boolean | null>(null)
    const [error, setError] = useState<string | null>(null)
    const id = `show-drafts-${repository}`
    async function save(next: boolean) {
        setPending(next)
        setError(null)
        try {
            await setDraftVisibility(repository, next)
        } catch {
            setError("Could not save draft visibility.")
        } finally {
            setPending(null)
        }
    }
    return <SettingsRow title={repositoryLabel(repository)} controlId={id} error={error}
        control={<Switch id={id} checked={pending ?? visible} disabled={pending !== null}
            onChange={next => { void save(next) }} />} />
}
