import type { Meta, StoryObj } from "@storybook/react-vite"
import { IdentityTrailing } from "./DocumentView"
import { BitbucketMark, GitHubMark } from "./icons"
import { OpenReaderControl } from "./OpenReaderControl"

/// The providers' marks as the pull-request header draws them: on the
/// provider control, in its text colour, beside the pop-out control, which
/// they must never be mistaken for (`pr-review-workspace`: *Compact Header
/// Controls*). The control carries the name; the mark is hidden from
/// assistive technology.
function ProviderControls() {
    return (
        <div className="detail-identity-inner pull-request-view-identity">
            <IdentityTrailing>
                <a className="pull-request-view-action pull-request-view-action--icon" href="#github"
                    aria-label="Open on GitHub" title="Open on GitHub">
                    <GitHubMark width={14} height={14} />
                </a>
                <a className="pull-request-view-action pull-request-view-action--icon" href="#bitbucket"
                    aria-label="Open on BitBucket" title="Open on BitBucket">
                    <BitbucketMark width={14} height={14} />
                </a>
                <OpenReaderControl onClick={() => {}} />
            </IdentityTrailing>
        </div>
    )
}

const meta = {
    title: "Components/Provider marks",
    component: ProviderControls,
} satisfies Meta<typeof ProviderControls>

export default meta
type Story = StoryObj<typeof meta>

/// GitHub's and BitBucket's marks on their provider controls, then the
/// pop-out control.
export const BothMarks: Story = {}
