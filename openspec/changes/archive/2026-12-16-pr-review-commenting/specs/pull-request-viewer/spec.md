## ADDED Requirements

### Requirement: Suggested Changes Render as Changes

A fence whose info string is `suggestion`, in pull-request content shown in a review thread, a draft comment or the Finish review sheet, SHALL render under the heading "Suggested change" as a small diff. When the comment is anchored to current lines the view renders, those lines SHALL show as removed and the fence's lines as added. Otherwise, as for an outdated thread, a file not loaded or a general comment, the fence's lines SHALL show as added alone. The fence's text SHALL render as escaped code under every rule of *Pull-Request Content Is Untrusted*, and nothing in it SHALL become markup. Rendering SHALL NOT change the body, apply the change or send anything. A `suggestion` fence anywhere else SHALL render as any other fence.

#### Scenario: A suggestion on current lines
- **WHEN** a thread on new lines 24–25 holds a comment whose `suggestion` fence has one line
- **THEN** the comment shows "Suggested change" with new lines 24 and 25 as removed and the fence's line as added

#### Scenario: An outdated suggestion
- **WHEN** a thread the provider reports outdated holds a `suggestion` fence
- **THEN** the comment shows "Suggested change" with the fence's lines as added only

#### Scenario: A draft's suggestion
- **WHEN** the reviewer adds a comment whose body holds a `suggestion` block on new lines 24–27
- **THEN** the draft card and the Finish review sheet show it as a change against those lines
