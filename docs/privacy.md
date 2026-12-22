# Privacy: what stays on your computer and what leaves it

Brooklet has no accounts, no server of its own, no analytics and no telemetry. It does not check for updates by itself. This page lists every connection it can make.

## Where your data is

Everything is in one folder of plain JSON files:

| How you run it | Folder |
|---|---|
| Mac app | `~/Library/Application Support/Brooklet/data` |
| Windows app | `%APPDATA%\Brooklet\data` |
| Linux app | `~/.config/Brooklet/data` |
| From source (`cargo run -p brooklet`) | `data/` in the folder you run it from, or wherever `DATA_DIR` points |

**Settings > Your data** shows the folder, saves a backup, restores one, and erases everything. Your own rules, and what you told the AI about yourself, are in the same folder and in the backup. Files are created readable by your user account only.

## What leaves your computer

| When | Goes to | What |
|---|---|---|
| You connect or sync a bank | Plaid (`plaid.com`) | Your Plaid keys and the connection's token, and, while you connect a bank, the address of the app on this computer (`http://localhost…` or `http://127.0.0.1…`), so its page can send you back. Plaid sends your transactions back. |
| You ask the assistant something, ask for budget suggestions, or let it file new merchants | The AI provider you chose | See [what is sent](ai.md#what-is-sent-and-when). With Ollama or LM Studio this stays on your computer. |
| You turn on **Merchant logos** (off by default) | Each merchant's own website | A request for that site's icon. Nothing about your transactions. |
| You click a link to a website | Your web browser | Only the link. |

That is the whole list. With CSV import, no AI (or a local one) and logos off, Brooklet never connects to anything.

## How the app is closed off

- The app is a small web server that listens on this computer only (`127.0.0.1`) and refuses requests that do not come from its own page. Another website open in your browser cannot read your data or make changes through it.
- The page loads no scripts, fonts or styles from the internet, and its content policy forbids it from connecting anywhere but the app itself.
- The desktop window shows the app's own pages and nothing else, and the page has no way to reach your files: it can only talk to the app's own server. Any link to the web opens in your browser instead.
- The AI model is sent text and sends text back. It is given no tools, and the app adds that rule to every request whatever you write in **Settings > AI > Advanced**.

## Where keys are kept

Your Plaid keys and AI provider keys are saved separately from everything else, are never sent back to the page once saved, and are not included in backups.

They are kept in one file in the data folder, `secrets.json`, which only your user account can read (on Windows it sits in your own profile, which other accounts on the PC cannot open). If you run from source you can use environment variables instead; see `.env.example`.

Brooklet does not use the Mac Keychain or Windows' own key store yet. On a Mac the Keychain ties a saved key to the app's signature, and until the download is signed with a paid Apple certificate that would mean a password prompt after every update. One plain file, the same on every system, is the trade for now.

Bank connection tokens from Plaid are stored in the data folder and are included in backups, so treat a backup file as private.

## What the AI can do

The AI model never gets access to anything. Brooklet sends it text and reads text back. Changes it suggests are shown to you first; see [The AI assistant](ai.md#what-it-can-and-cannot-do).

## Removing everything

**Settings > Your data > Erase everything** disconnects your banks at Plaid and deletes every transaction, category, budget, setting and saved key from this computer. Deleting the data folder by hand does the same for the files, but leaves the connections open at Plaid until you remove them in the Plaid dashboard.
