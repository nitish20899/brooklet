# Contributing to Brooklet

Thank you for wanting to help. Brooklet aims to be the personal finance app you can hand to anyone: simple, private, and useful within five minutes. Changes that keep it that way are very welcome.

## What makes a good change

- **Simple first.** A feature earns its place if most people would use it. When in doubt, open an issue and talk it through before writing code.
- **Nothing leaves the computer by surprise.** Any new connection to the outside must be something the person turned on, and must be listed in [docs/privacy.md](docs/privacy.md).
- **The AI proposes, the person decides.** The assistant never changes data without approval, apart from filing never-seen merchants, which can be undone and switched off. Whatever a person writes in the AI's instructions, the app's own rules (no tools, the reply format) are added after it.
- **Few dependencies.** The server is one Rust crate. The page is plain HTML, CSS and JavaScript with no build step and nothing from npm. Please keep it that way unless there is a strong reason.
- **Plain words.** Text in the app is written for someone who has never heard of an API.

## Running it

You need [Rust](https://rustup.rs) (1.94.1 or newer), and [Node.js](https://nodejs.org) 20 or newer for the tests. On Windows, Rust's installer also asks for the Visual Studio C++ build tools.

```bash
cargo run -p brooklet        # the app, at http://localhost:4319
npm test                     # builds the server and runs the whole test suite against it
```

The page in `public/` is built into the program, so restart `cargo run` after changing it.

The desktop window is a second, small crate:

```bash
cargo install tauri-cli --version "^2" --locked     # once
cargo tauri dev              # the app in its window
npm run smoke                # starts the desktop app on a throwaway folder and checks that it comes up
cargo tauri build            # the app and installer for this computer
```

The tests start their own copies of the server on throwaway folders and talk to stand-in Plaid and AI servers (`test/fake-*.js`). They never touch your data and never call a real service. Please add a check for anything you change; `test/e2e.js` is one file, read top to bottom. The tests are in JavaScript because they only ever speak HTTP to the server: they describe what the app does, not how it is written.

## Finding your way around

| Path | What it is |
|---|---|
| `crates/brooklet/src/lib.rs` | What the crate offers: `start(Options)`, and the `Desktop` trait a window implements |
| `crates/brooklet/src/main.rs` | The `brooklet` program: the server by itself, for a browser |
| `crates/brooklet/src/http.rs` | Which address does what, who may ask, and the headers every answer carries |
| `crates/brooklet/src/store.rs` | The data folder: plain JSON files, readable only by this user; keys in a file of their own |
| `crates/brooklet/src/plaid.rs` | Plaid: connecting a bank on Plaid's page, and bringing in what is new |
| `crates/brooklet/src/accounts.rs`, `csv.rs`, `sample.rs` | Accounts that are not a bank connection: an imported file, the sample, rows typed by hand |
| `crates/brooklet/src/data.rs` | What the page reads: every transaction with its category worked out, accounts, budgets, totals |
| `crates/brooklet/src/categories.rs`, `rules.rs`, `myrules.rs` | The categories, the built-in keyword rules, and rules people write themselves |
| `crates/brooklet/src/changes.rs`, `budgets.rs` | What a person changed (a category, a date, a deletion, a budget) and the month-by-month figures |
| `crates/brooklet/src/assistant.rs`, `filing.rs` | Everything asked of an AI model: the prompts, reading the reply, checking each proposed change |
| `crates/brooklet/src/ai/` | One adapter per AI provider, behind one interface |
| `crates/brooklet/src/js.rs`, `jsre.rs` | The app began in JavaScript and its files keep those habits (number formats, trimming, word boundaries); these keep them exact |
| `public/` | The page: `app.js` (chart and transactions), `setup.js` (the first-run guide), `accounts.js`, `budgets.js`, `chat.js`, `settings.js`, `styles.css` |
| `src-tauri/` | The desktop window around the server: opens links in your browser, shows the save dialog |
| `test/` | The tests and the stand-in services they use |
| `site/` | The project's web page: one HTML file, one stylesheet, one script, no build step. `python3 -m http.server --directory site` shows it at <http://localhost:8000> |

## Common contributions

- **Merchants from your country:** add patterns to the built-in keyword rules in `rules.rs`.
- **A bank's CSV layout that does not import:** add the column names to `csv.rs`, with a made-up sample in the tests. Never attach a real statement to an issue; change the names and numbers first.
- **A new AI provider:** if it speaks the OpenAI chat format, it is one entry in the list of providers in `ai/mod.rs`. Otherwise add an adapter beside the others in `ai/`.
- **The look of the page:** colours and sizes are variables at the top of `public/styles.css`, with a dark set underneath. Chart colours are in `categories.rs` and were checked for colour-blind readers; if you change them, check again.

## Pull requests

- Keep each pull request to one thing.
- Run `npm test` before you push. The same tests, and a start of the desktop app, run on Linux, macOS and Windows for every pull request.
- Run `cargo fmt --all` and `cargo clippy -p brooklet --all-targets` too: the checks refuse unformatted code and lint warnings.
- Never include real financial data, keys or tokens in code, tests, issues or screenshots. Use the sample data for screenshots.

By contributing you agree that your work is released under the project's [MIT licence](LICENSE), and to keep to the [code of conduct](CODE_OF_CONDUCT.md).
