# Changelog

## Not released yet

- **Ready to be signed.** Releases are now built so that Apple and Microsoft signatures go on every part of the download as soon as there are certificates for them ([how](docs/signing.md)), and each finished package is opened, installed, started and removed again before it can be released
- Each release lists the fingerprints of its files, and carries a public record that they were built from this repository, which anyone can check
- **Edit any part of a transaction.** Click it in the list to change its name, category, date, amount, whether it was money in or out, and its currency, or to delete it. A name and category can be for every transaction from that merchant, new ones included. What the bank sent is kept, so each change can be put back
- **Paid in another currency?** Pick it, and say what it came to in your own, which is what your totals use. The next time, the app fills that in from your last rate. It never looks rates up online
- **Changes to a pending purchase stay with it.** Before, a new date or category was lost when the purchase settled, because the bank then gives it a new number
- The assistant can propose a new name and a corrected amount as well, and you approve them like any other change
- **A welcome for new people.** The first time you open the app it takes the whole window: what Brooklet does, a picture of a made-up month, and the four things that set it apart, said up front (your data stays on this computer, the AI can run locally, banks connect through your own Plaid account, and it is built in Rust so it stays light). **Get started** leads to the ways in (connect a bank, import a file, or look around with the sample), and the bank guide follows from there. It is shown once; after that an empty app goes straight to the ways in
- **Setting up asks about AI.** Once your first transactions are in, the guide asks whether you would like to use AI, and whose: a model on this computer (it says so if Ollama or LM Studio is already running) or a cloud provider with your own key. It checks the connection on the spot, says what would leave your computer, and takes no for an answer. If you were here before this version and never chose, one line on the cash flow page asks once
- **It shows what the AI can do** before asking: answer questions, make edits, set up rules, set budgets, each with an example of what to say
- **Then it asks about budgets.** With AI on, it works out a cap for each category from your last two whole months and fills them in for you to change; without it, type your own or start from your averages. Nothing is set until you save, and you can skip it and use the Budgets page later. If your bank is still sending older transactions, it waits for them, or carries on with what is there if you say so
- **An AI tool found on this computer is offered, not taken.** Before, the Antigravity command-line tool was used without asking when the app found it. Now it is a choice in the list. Where it is already at work, nothing changes
- **A bank link from Plaid's command-line tool is offered, not taken.** Before, a link the tool held was picked up the moment the app first started. Now the app says it found one and waits for **Use this link**. Where the tool's link is already in use, nothing changes
- **You are brought back from Plaid.** When you finish connecting a bank, Plaid's page used to stop at "Success!" with no way on. Now its tab closes itself and the app carries on; in the desktop app, the window comes to the front
- **Restore a backup** and **Settings** can be reached from the welcome, for anyone moving from another computer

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
