<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="92" alt="">

# Brooklet

### See where your money goes. On your own computer.

A simple, private personal finance app for Mac and Windows.<br>
One picture of your month, budgets that sit on it, and an AI assistant of your choice.

**No account. No subscription. No server of ours.**

**[nitish20899.github.io/brooklet](https://nitish20899.github.io/brooklet/)**

[![Tests](https://github.com/nitish20899/brooklet/actions/workflows/ci.yml/badge.svg)](https://github.com/nitish20899/brooklet/actions/workflows/ci.yml)
[![Status: beta](https://img.shields.io/badge/status-beta-f2a600.svg)](#roadmap)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-0c7489.svg)](LICENSE)
![Runs on macOS, Windows and Linux](https://img.shields.io/badge/runs%20on-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-1d1d1f.svg)
![Built with Rust and Tauri](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-b7410e.svg)
[![Pull requests welcome](https://img.shields.io/badge/pull%20requests-welcome-00b894.svg)](CONTRIBUTING.md)

<a href="https://github.com/nitish20899/brooklet/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Mac-1d1d1f?style=for-the-badge&logo=apple&logoColor=white" alt="Download for Mac"></a>
&nbsp;
<a href="https://github.com/nitish20899/brooklet/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Windows-0c7489?style=for-the-badge" alt="Download for Windows"></a>
&nbsp;
<a href="#build-it-yourself"><img src="https://img.shields.io/badge/Build%20from%20source-6e6e73?style=for-the-badge" alt="Build from source"></a>

<br><br>

<img src="docs/images/cash-flow.png" width="920" alt="Brooklet's cash flow page: what came in, what went out and what is left, then a chart of income flowing into spending categories, with the transactions underneath">

</div>

> [!NOTE]
> **Brooklet is in beta.** Version 0.2.0 does everything described here, but it is young: expect rough edges, and back up your data now and then (**Settings > Your data**). A stable 1.0 is being worked on. If something breaks or confuses you, [open an issue](https://github.com/nitish20899/brooklet/issues); that is what a beta is for.

## Why Brooklet

Most money apps ask you to hand your bank sign-in and every transaction you make to a company, and then charge you each month to look at them. Brooklet turns that around. The app runs on your computer, your transactions are files in a folder you own, and your banks are connected with Plaid keys that belong to you.

| | **Brooklet** | A typical budgeting app | A spreadsheet |
|---|---|---|---|
| Price | Free and open source | A monthly subscription | Free |
| Where your transactions live | A folder on your computer | The company's servers | Your computer |
| Signing up | Nothing to sign up for | An account and a card | Nothing |
| New transactions arrive by themselves | Yes, through your own Plaid keys | Yes | No |
| AI assistant | Any provider you like, or a model on your own computer | Theirs, if there is one | No |
| Works with the internet off | Yes; only refreshing a bank needs it | No | Yes |
| You can read the code | Yes | No | Not applicable |

## What you get

| | |
|---|---|
| **One picture of your month** | What came in, what went out, and what is left, then a chart of income flowing into your categories. Pick this month, last month or any dates. Click a category to see just its transactions. |
| **Yours to correct** | Click any transaction to change its name, category, date, amount or currency, or to delete it. What the bank sent is kept, so every change can be put back. |
| **Every account in one place** | Connect as many banks as you like. See them all together or one at a time, refresh one, reconnect it when a sign-in expires, rename it, remove it. |
| **A welcome, then a guide** | The first time you open it, Brooklet shows what it does and asks how you want to start. Choose your bank and it walks you through getting free Plaid keys and connecting, step by step, checking the keys before you get to your bank's page. Then it asks whether you want AI, and whether you want budgets; either can be skipped. No documentation needed. |
| **Budgets that sit on the chart** | Give a category a monthly cap and see, on the same chart, what is left and what went over. |
| **Categories that stay right** | Change a category once and the app remembers it for that merchant. Add rules of your own ("anything with *farm stand* in it is Groceries"), which apply to new transactions as they arrive. |
| **An assistant that asks first** | "Where did my money go in November?" "Put my coffee under Coffee Shops and cap it at $40." It proposes changes as a list; nothing happens until you approve. |
| **An assistant that knows you** | Tell the AI about yourself in your own words, once, and it is told every time. If you want to go further, reword its instructions. |
| **Yours to keep** | Back up to one file, restore it anywhere, export a CSV, erase everything with one button. |

## A look around

<table>
<tr>
<td colspan="2"><img src="docs/images/welcome.png" alt="The welcome a new person sees: what Brooklet does, a chart of a made-up month, a Get started button, and four points: your data stays on this computer, AI that can run locally, your own Plaid account, built in Rust"><br><sub><b>The welcome.</b> What a new person sees first: what the app does, what sets it apart, then how to start.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/setup-guide.png" alt="The setup guide: paste your two Plaid keys, with a sketch of where to find them"><br><sub><b>The setup guide.</b> Step by step from nothing to a connected bank, then AI and budgets if you want them.</sub></td>
<td width="50%"><img src="docs/images/accounts.png" alt="The Accounts page listing a bank and its accounts, with the things you can do to each"><br><sub><b>Accounts.</b> Every bank, what it holds, and what you can do with it.</sub></td>
</tr>
<tr>
<td><img src="docs/images/budgets-on-chart.png" alt="Budgets shown on the chart, with what is left or over for each category"><br><sub><b>Budgets on the chart.</b> Spent, room left and over the cap, per category.</sub></td>
<td><img src="docs/images/rules.png" alt="Rules: when the description contains some text, file it under a category"><br><sub><b>Rules.</b> Tell the app once how something should be filed.</sub></td>
</tr>
<tr>
<td><img src="docs/images/ai.png" alt="AI settings: telling the AI what it should know, and rewording its instructions"><br><sub><b>Your AI, your way.</b> Pick the provider, tell it what it should know.</sub></td>
<td><img src="docs/images/dark.png" alt="The cash flow page in dark mode"><br><sub><b>Dark mode.</b> Colours chosen for it, not just flipped.</sub></td>
</tr>
</table>

Every picture here shows the made-up household that ships with the app, so you can open exactly this yourself.

## Install

Download the latest version from the **[Releases page](https://github.com/nitish20899/brooklet/releases)**:

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Brooklet_…_aarch64.dmg` |
| Mac with an Intel chip | `Brooklet_…_x64.dmg` |
| Windows 10 or 11 | `Brooklet_…_x64-setup.exe` |

On Linux, [build it yourself](#build-it-yourself); it takes one command.

The Mac app needs macOS 13 or newer. The Windows app uses the web view that comes with Windows 10 and 11, and fetches it from Microsoft if yours is missing.

Brooklet does not update itself: when there is a new version, download it from the same page and install it over the old one. Your data is kept.

<details>
<summary><b>The first time you open it</b> (your computer will warn you once)</summary>

<br>

The downloads are not yet signed with a paid Apple or Microsoft certificate.

**On a Mac:** open the `.dmg` and drag Brooklet to Applications. Open it; macOS says it could not verify the app. Click **Done**, then go to **System Settings > Privacy & Security**, scroll down to the message about Brooklet, and click **Open Anyway**. You only do this once. (If macOS says the app "is damaged", run `xattr -dr com.apple.quarantine /Applications/Brooklet.app` in Terminal and open it again.)

**On Windows:** run the installer. If a blue "Windows protected your PC" box appears, click **More info**, then **Run anyway**. On PCs with Smart App Control switched on, Windows may refuse unsigned apps outright; in that case build Brooklet from the source.

If you would rather not trust a download at all, [build the app yourself](#build-it-yourself).

</details>

## Three ways to get your money in

When you first open Brooklet it welcomes you and offers all three, and you can mix them later: a connected bank, a file from another, and cash you type in.

| | | |
|---|---|---|
| **Connect my bank** | New transactions arrive by themselves. Uses [Plaid](https://plaid.com) with your own free keys; your bank sign-in happens on Plaid's page and Brooklet never sees it. | The app walks you through it. The same guide in writing: **[Connecting banks with Plaid](docs/plaid.md)**. |
| **Import a file** | Download a CSV file of your transactions from your bank's website and choose it. Nothing to sign up for. | Brooklet works out which column is which, shows a preview before saving anything, and skips what it already has when you import a newer file. |
| **Look around first** | A made-up household with four months of transactions. | One click to add, one to remove. |

## The AI assistant

Optional, and off until you choose a provider. The setup guide asks once; **Settings > AI** is there any time after.

| Runs on your computer | Runs in the cloud, with your own key |
|---|---|
| [Ollama](https://ollama.com), [LM Studio](https://lmstudio.ai) | Anthropic (Claude), OpenAI, Google Gemini, OpenRouter, or any server that speaks the OpenAI chat format |

- **It runs where you say.** With a local model nothing leaves your computer. A cloud provider gets only what a question needs, and the app lists exactly what that is.
- **It cannot change anything by itself.** Proposed changes appear as a list; you untick what you do not want and press Apply.
- **It files new merchants for you**, marks them so you can see which ones, and lets you undo any of them.
- **It listens.** *What the AI should know* is a box where you describe yourself in plain words: when you are paid, what a merchant really is, what you are saving for. Under *Advanced* you can reword the instructions the app gives it for answering, filing and budgeting. The app keeps its own safety rules whatever you write there.

Everything about it, including exactly what is sent: **[The AI assistant](docs/ai.md)**.

## Private by design

- **No accounts, no analytics, no telemetry.** Brooklet does not even check for updates by itself.
- **It talks to three kinds of place, and only when you ask:** Plaid if you connect a bank, the AI provider you chose if you use the assistant, and a merchant's own website for its icon if you turn logos on.
- **Your data is plain files** in one folder, readable only by your user account. Back it up, move it, delete it.
- **Keys stay put.** Your Plaid and AI keys are saved apart from everything else, never shown again, and left out of backups.

The full list, and how the app is closed off from the rest of your computer: **[Privacy](docs/privacy.md)**.

## Small and quick

Brooklet is written in Rust, with a [Tauri](https://tauri.app) window that uses the web view already on your computer. Version 0.1, which was never released, was a Node.js server in an Electron window; the same app, measured on the same Mac:

| | 0.1: Node.js + Electron | 0.2: Rust + Tauri |
|---|---|---|
| The download (Mac, Apple silicon) | 117 MB | **4 MB** |
| The app on disk | 278 MB | **8 MB** |
| Memory with the sample household open | about 520 MB | **about 300 MB** |
| …of which the server itself | 61 MB | **15 MB** |
| From launch until the server answers | 0.27 s | **0.10 s** |
| From launch until the first page has loaded | 0.48 s | 0.44 s |
| Answering the page's main request | 2.2 ms | 1.9 ms |

<sub>Medians of repeated runs on an Apple M2 Pro, both apps holding the same made-up household of 127 transactions. Memory counts every process that belongs to the app, the web view's included.</sub>

What changed is the weight: a thirtieth of the download and a little over half the memory, most of what is left being the system's web view. What did not change is how it feels to click around. That was already instant, because the page asks the server for a few milliseconds of work and then draws the chart itself, with the same code in both versions.

## Build it yourself

You need [Rust](https://rustup.rs) (1.94.1 or newer). On Windows, its installer also asks for the Visual Studio C++ build tools.

```bash
git clone https://github.com/nitish20899/brooklet.git
cd brooklet
cargo run --release -p brooklet
```

That starts Brooklet's server; open <http://localhost:4319> in your browser. On a Mac or Linux, `./start.sh` does both steps for you. Your data goes in a `data` folder beside the code. Optional settings for running this way are described in [`.env.example`](.env.example).

To build the desktop app for the computer you are on:

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

The app and its installer land in `src-tauri/target/release/bundle`. On Linux, install [Tauri's system packages](https://tauri.app/start/prerequisites/#linux) first.

<details>
<summary>If the Mac build stops at "resource fork, Finder information, or similar detritus not allowed"</summary>

<br>

The project is in a folder that macOS decorates with extra file attributes (Desktop and Documents are synced by iCloud on many Macs). Build from a folder elsewhere, or send the output somewhere else:

```bash
CARGO_TARGET_DIR=/tmp/brooklet-target cargo tauri build
```

</details>

<details>
<summary>If the Mac build stops at "failed to run xattr: option -r not recognized"</summary>

<br>

Another `xattr` (often one that came with a Python environment) is ahead of the system's own on your `PATH`. Put the system's first for the build:

```bash
PATH="/usr/bin:$PATH" cargo tauri build
```

</details>

### Tests

The whole app is tested from the outside, against stand-in Plaid and AI servers. The tests are written in JavaScript, so they need [Node.js](https://nodejs.org) 20 or newer, and nothing else from npm:

```bash
npm test
```

They never touch your data and never call a real service.

## How it is put together

```mermaid
flowchart LR
    page["The page<br>plain HTML, CSS and JavaScript"]
    server["The local server<br>Rust, listens on this computer only"]
    data[("Your data folder<br>plain JSON files")]
    plaid["Plaid<br>with your own keys"]
    ai["Your AI provider<br>or a model on this computer"]
    page <--> server
    server <--> data
    server -. "only if you connect a bank" .-> plaid
    server -. "only if you use the assistant" .-> ai
```

| Path | What it is |
|---|---|
| `crates/brooklet/` | The server: every route, Plaid, CSV import, categories, budgets, the AI providers, backup |
| `public/` | The page it serves, built into the program |
| `src-tauri/` | The desktop window around the server |
| `test/` | The tests, and the stand-in services they use |
| `docs/` | The longer guides: connecting banks, the assistant, privacy |
| `site/` | The project's web page |

[CONTRIBUTING.md](CONTRIBUTING.md) has the full map.

## What it is not

Brooklet is deliberately small. It does not track investments or net worth, convert between currencies, sync between devices, or come as a phone app. It shows one currency, which you choose in Settings.

## Roadmap

Brooklet is in beta. The road to a stable 1.0:

- [ ] The rough edges people report during the beta, smoothed out
- [ ] Downloads signed by Apple and Microsoft, so the first-run warning goes away
- [ ] Packages for Linux
- [ ] A view of recurring bills and subscriptions
- [ ] More bank file layouts read without any help
- [ ] Translations

Have an idea? [Open an issue](https://github.com/nitish20899/brooklet/issues) and say what you would use it for.

## Contributing

Ideas, bug reports and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and please keep to the [code of conduct](CODE_OF_CONDUCT.md). For security problems, see [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE). Brooklet is not affiliated with Plaid or with any AI provider.
