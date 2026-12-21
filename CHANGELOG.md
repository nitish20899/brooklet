# Changelog

## 0.2.0 (beta)

The first public version, and a beta: it works, it is young, and a stable 1.0 is being worked on. Rewritten in Rust, with a look of its own.

- **Smaller and quicker.** The server is now a Rust program and the window is Tauri, using the web view already on your computer, in place of Node.js and Electron. Your data folder is the same one, so everything carries over
- **A guide for first run.** Getting free Plaid keys and connecting a bank, step by step, with the keys checked before you reach your bank's page
- **An Accounts page.** Every bank and what it holds; refresh one, update which accounts it shares, reconnect it, rename it, remove it. Accounts are listed in the sidebar, and one click shows the chart and the list for that account alone
- **Rules of your own.** "When the description contains … file it under …", with a preview of what a rule would catch. The assistant can propose rules too
- **What the AI should know.** Tell the assistant about yourself once. Under Advanced, reword the instructions it is given for answering, filing and budgeting
- **A new look.** An overview of in, out and left over with a comparison to the period before; category pills; search in the transaction list; new chart colours checked for colour-blind readers, with their own dark-mode steps
- Saving a backup or a CSV from the desktop app asks where to put it
- Keys are kept the same way on every system: in a file only your user account can read

## 0.1.0

The first version, built with Node.js and Electron. It was never released, and this repository's history starts at 0.2.0.

- Cash flow chart from income to categories, for any dates, with the transactions underneath
- Transactions from banks through Plaid (with your own keys), from CSV files, typed in by hand, or a made-up household to try things out
- Categories you can rename, regroup and add to; change a category, a date, or remove a transaction, one at a time or many at once
- Monthly budgets per category, shown on the chart
- An optional AI assistant with the provider of your choice, including models that run on your own computer: questions, proposed changes you approve, budget suggestions, and filing of new merchants
- Backup, restore and erase
- Light and dark mode
- Desktop apps for macOS (13 or newer) and Windows; runs from source anywhere Node.js does
