import { useEffect, useState } from "react"
import {
    getDraftVisibility,
    onBitbucketPullRequestsUpdated,
    onGithubPullRequestsUpdated,
    setDraftVisibility,
} from "../../api"
import { repositoryLabel } from "../../fileGroups"
import type { DraftVisibility } from "../../types"
import { SettingsRow } from "./SettingsRow"
import { Switch } from "./Switch"

export function DraftVisibilityRows() {
    const [rows, setRows] = useState<DraftVisibility | null>(null)
    const [error, setError] = useState<string | null>(null)

    useEffect(() => {
        let revision = 0
        let mounted = true
        const refresh = async () => {
            const request = ++revision
            try {
                const result = await getDraftVisibility()
                if (mounted && request === revision) {
                    setRows(result)
                    setError(null)
                }
            } catch {
                if (mounted && request === revision) { setError("Could not load draft visibility.") }
            }
        }
        const onUpdate = () => { void refresh() }
        const listeners = [onGithubPullRequestsUpdated(onUpdate), onBitbucketPullRequestsUpdated(onUpdate)]
        void Promise.allSettled(listeners).then(() => { if (mounted) { void refresh() } })
        return () => {
            mounted = false
            for (const listener of listeners) { void listener.then(off => off()).catch(() => {}) }
        }
    }, [])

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
