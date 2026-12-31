# Signing macOS releases

macOS releases are signed with a Developer ID certificate and notarized by Apple
from the version named by `FIRST_SIGNED_RELEASE` in `site/src/site-config.ts`.
While it is `null`, releases are unsigned and nothing below is needed. Once it
names a version, a release from that version on that cannot be signed fails; it is
never published unsigned.

## Switch it on

Work in a private folder outside the repository, and delete it at the end.

1. **Create the certificate.** Only the Account Holder of the Apple Developer
   team (Avant Media LTD, `9GZEWFDWZ3`) can do this.
   - In Keychain Access, choose *Certificate Assistant ▸ Request a Certificate
     From a Certificate Authority*, and save the request to disk.
   - On [developer.apple.com](https://developer.apple.com/account/resources/certificates/add),
     create a **Developer ID Application** certificate from that request, with the
     G2 intermediate. Download it and open it, so it joins its private key.

2. **Export it.** In Keychain Access ▸ *My Certificates*, select only the
   "Developer ID Application" entry and export it as `certificate.p12`, with a
   strong password. Do not convert the file with OpenSSL: macOS may then refuse
   to import it. Keep a copy of the file and its password in a password manager.

3. **Create the notarization key.** In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api)
   ▸ *Users and Access ▸ Integrations ▸ Team Keys*, create a key with *Developer*
   access. It must be a team key; individual keys do not work here. Download the
   `.p8` file, which Apple offers only once, and note the key ID and issuer ID.

4. **Create the GitHub environment**, limited to `master` and `v*` tags:

   ```sh
   repo=avantmedialtd/specforge
   gh api -X PUT "repos/$repo/environments/release-signing" \
     -F 'deployment_branch_policy[protected_branches]=false' \
     -F 'deployment_branch_policy[custom_branch_policies]=true'
   gh api "repos/$repo/environments/release-signing/deployment-branch-policies" \
     -f name=master -f type=branch
   gh api "repos/$repo/environments/release-signing/deployment-branch-policies" \
     -f name='v*' -f type=tag
   ```

   Anyone who can push to `master` or push a `v*` tag can use these secrets.

5. **Add the secrets** to the environment, not to the repository:

   ```sh
   secret() { gh secret set "$1" --repo avantmedialtd/specforge --env release-signing; }
   base64 -i certificate.p12 | secret APPLE_CERTIFICATE
   secret APPLE_API_KEY_P8 < AuthKey_XXXXXXXXXX.p8
   secret APPLE_CERTIFICATE_PASSWORD   # these three ask for the value
   secret APPLE_API_KEY_ID
   secret APPLE_API_ISSUER
   ```

6. **Rehearse.** This builds, signs and notarizes, and publishes nothing:

   ```sh
   gh workflow run signing-rehearsal.yml --ref master
   ```

   When it passes, download its `macos-bundles` artifact in a browser, open the
   disk image and start the app. macOS should name Apple's check and offer *Open*.

   Apple can be slow with a team's first submissions. If the job gives up waiting,
   the log has the submission id; ask for its state, and rehearse again once it is
   accepted:

   ```sh
   xcrun notarytool info <id> --key AuthKey_XXXXXXXXXX.p8 --key-id <key-id> --issuer <issuer-id>
   ```

7. **Name the first signed release.** Set `FIRST_SIGNED_RELEASE` to the next
   version, for example `'0.31.0'`, on master before running `/release`. Keep the
   declaration on one line with single quotes; the release workflow rejects any
   other form.

## Renew the certificate

A Developer ID Application certificate lasts five years; Keychain Access shows
the date. Releases already published keep working after it expires, because their
signatures carry a timestamp. New ones cannot be signed.

Before it expires, repeat steps 1 and 2, replace `APPLE_CERTIFICATE` and
`APPLE_CERTIFICATE_PASSWORD` as in step 5, and rehearse. Do not revoke the old
certificate: revoking can block software that was signed with it.

The notarization key does not expire. If it leaks, revoke it in App Store Connect,
then repeat step 3 and replace the three `APPLE_API_*` secrets.

## Try the script locally

`scripts/macos-sign.sh --ad-hoc` runs everything except the certificate, Apple's
services and Gatekeeper. Its header lists the input it expects.
