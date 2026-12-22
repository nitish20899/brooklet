# Security

Brooklet handles bank transactions and API keys, so reports of security problems are taken seriously.

## Reporting a problem

Please do not open a public issue for a security problem. Use **Security > Report a vulnerability** on this repository (GitHub's private reporting), and include how to reproduce it. You will get a reply as soon as the maintainers can manage, and credit in the release notes if you would like it.

## What the app defends against

- **Other websites in your browser.** The local server answers on `127.0.0.1` only, checks the `Host` header, and accepts changes only from its own page (same-origin check plus a custom request header a foreign page cannot send). A strict content security policy stops the page from loading outside scripts or connecting elsewhere.
- **Keys leaking through the page.** Saved keys are never sent back to the page, never written to logs, and are left out of backups. See [where keys are kept](docs/privacy.md#where-keys-are-kept).
- **An AI model acting on its own.** Models are given no tools. Their proposals are checked against your data and shown to you before anything changes. Text inside transaction descriptions is treated as data. The instructions a person can reword in Settings never replace the app's own rules, which are added after them.
- **The desktop window.** It shows only the app's own pages: any other address is refused and handed to your browser. The page is given none of the window's own commands, so it can do nothing a browser tab could not. The two things the window does for it, opening a link in your browser and saving a file where you choose, go through the local server, which accepts only web addresses for the first and writes only the file you picked for the second.

## What it does not defend against

- Other programs running as you on the same computer. They can read the data folder, as they can read your other files. Use your operating system's disk encryption and a locked account.
- A stolen backup file. Backups contain your transactions and your bank connection tokens.

## Checking a download

Releases after 0.2.0 come with `SHA256SUMS.txt` and a record, kept by GitHub, of the commit each file was built from. With the [GitHub command-line tool](https://cli.github.com), `gh attestation verify <file> --repo nitish20899/brooklet` tells you whether a file really came from this repository's release build.

## Unsigned builds

The Mac and Windows downloads are not yet signed with a paid developer certificate, which is why your system warns you the first time. If you would rather not trust a download, build the app yourself from the source; the [README](README.md#build-it-yourself) has the two commands.
