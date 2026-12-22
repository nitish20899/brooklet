# Signing the downloads

For whoever makes the releases. People who only use Brooklet do not need any of this.

A signature tells macOS and Windows who made a program and that nobody has changed it since. Without one, both warn people before opening the app, and some computers refuse it. The [release workflow](../.github/workflows/release.yml) does all the signing by itself; what it needs is a certificate from each side, and only a person can get those, because Apple and Microsoft check who you are.

| | Mac | Windows |
|---|---|---|
| **What to get** | [Apple Developer Program](https://developer.apple.com/programs/enroll/), as an individual | [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/), Basic plan |
| **Cost** | US$99 a year | from US$9.99 a month |
| **Who can** | Anyone of legal age, with an ID | Individuals in the United States and Canada; organisations in more places |
| **Wait** | Usually days | 1 to 30 business days for the identity check |
| **What people see** | Your legal name, and no block | Your legal name; a blue box may still appear at first |

Until these are in place the workflow still runs: the Mac app gets a local signature, the Windows one none, and the release notes say so.

## Before you start

On GitHub, open **Settings > Environments**, create one called `release`, and allow it for the branch `main` and tags `v*` only. The keys go in there, where no other workflow can read them. Turn on two-factor sign-in for GitHub, Apple and Microsoft if it is not on already.

Never put a key in the repository, an issue or a chat. The commands below hand each one straight to GitHub, which keeps it hidden from then on. Run them in the repository's folder.

## Mac

1. Join the Apple Developer Program. Your legal name is what people will see.
2. In Xcode, open **Settings > Accounts**, choose your account, then **Manage Certificates > + > Developer ID Application**. ("Apple Development" is a different kind, and does not work for downloads.) Only the account's holder can make this one.
3. In **Keychain Access > My Certificates**, right-click "Developer ID Application: …", choose **Export**, and save it as `brooklet.p12` with a strong password. Keep a copy of both somewhere safe.
4. In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api), under **Users and Access > Integrations > Team Keys**, make a key with **Developer** access. Download the `.p8` file (this works only once), and note the Key ID and, above the list, the Issuer ID.
5. Hand them to GitHub. The ones without a file ask you to paste the value:

   ```bash
   base64 -i brooklet.p12 | gh secret set APPLE_CERTIFICATE --env release
   gh secret set APPLE_CERTIFICATE_PASSWORD --env release
   gh secret set APPLE_API_KEY_P8 --env release < AuthKey_XXXXXXXXXX.p8
   gh secret set APPLE_API_KEY_ID --env release
   gh secret set APPLE_API_ISSUER --env release
   ```

Apple looks at the first app from a new account more slowly, sometimes for hours. If a build runs out of time waiting, run it again later.

## Windows

1. Make an Azure account with a **pay-as-you-go** subscription (a free trial does not work). The billing account must be of the type *Individual*, with your name and address exactly as on your ID.
2. In the Azure portal, create an **Artifact Signing account**. Remember its region: each one has its own [address](https://learn.microsoft.com/azure/artifact-signing/how-to-signing-integrations), such as `https://eus.codesigning.azure.net` for East US.
3. Give yourself the role **Artifact Signing Identity Verifier** on it, then start an **Identity validation** for an individual, of the kind **Public**.
4. Once it is approved, create a **certificate profile** of the type **Public Trust**.
5. Under **Microsoft Entra ID > App registrations**, register an app called `brooklet-release`. Under **Certificates & secrets > Federated credentials**, add one for **GitHub Actions**: this repository, entity type **Environment**, name `release`. This is how Azure recognises the workflow, so there is no password to store or leak.
6. On the certificate profile, give `brooklet-release` the role **Artifact Signing Certificate Profile Signer**.
7. Tell GitHub where to find it all:

   ```bash
   gh secret set AZURE_CLIENT_ID --env release
   gh secret set AZURE_TENANT_ID --env release
   gh secret set AZURE_SUBSCRIPTION_ID --env release
   gh variable set AZURE_SIGNING_ENDPOINT --env release
   gh variable set AZURE_SIGNING_PROFILE --env release
   gh variable set AZURE_SIGNING_ACCOUNT --env release
   ```

   Set the last one last: it is the switch that turns signing on.

**About the blue "Windows protected your PC" box.** A signature alone does not make it go away. Windows waits until a publisher's files have been downloaded and run by enough people without trouble, which can take weeks, and [the most expensive certificates no longer skip that](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation). What helps: sign every release, always with the same identity, and never change a file after it is signed. If Microsoft Defender ever calls the installer harmful, [report it as a mistake](https://www.microsoft.com/wdsi/filesubmission).

**Other ways.** The [SignPath Foundation](https://signpath.org) signs open-source projects for free; downloads then carry its name in place of yours, and it approves projects one by one. The Microsoft Store signs what it hands out for free and shows no warning, but wants a different kind of package.

## Trying it out

**Actions > Release > Run workflow** makes the same packages with the same checks and releases nothing. The files are attached to the run for a week. Without a Windows certificate, a trial signs with a throwaway one to prove that every part gets signed; do not hand those files out.

Each package has to pass [packaging/check.js](../packaging/check.js) before it goes any further. On a Mac: the disk image opens and holds only the app, the signature covers every file, the hardened runtime is on, no special permissions are asked for, and with a certificate, macOS itself accepts the app and the disk image and Apple's approval is attached to both. On Windows: the installer, the app and the uninstaller are each signed and time-stamped, Microsoft Defender finds nothing, and it installs, starts and uninstalls cleanly without an administrator.

## Making a release

Set the new version in `src-tauri/tauri.conf.json`, the two `Cargo.toml` files and `package.json`, update the changelog, and push a tag such as `v0.2.1`. The workflow leaves a draft release. Download the files from it, open them on a computer that has never seen Brooklet, and publish it when you are happy.

## If a key gets out

Revoke it first, then make a new one: the Apple key under **App Store Connect > Users and Access**, the Apple certificate by writing to `product-security@apple.com`, and the Windows certificate in its profile in the Azure portal. Revoking a certificate stops apps already signed with it from opening, so also publish a new release.
