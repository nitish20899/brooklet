# Connecting banks with Plaid

Brooklet connects to banks through [Plaid](https://plaid.com), the service most finance apps use for this. The difference is that you use **your own Plaid keys**, so your bank data travels from Plaid straight to your computer. There is no Brooklet server in between, because there is no Brooklet server at all.

**You do not need this page to get set up.** The app walks you through all of it: open Brooklet, choose **Connect my bank**, and follow the four steps. It takes about ten minutes, once. This page is the same guide in writing, with a little more detail.

If you would rather not sign up for anything, [import a CSV file](../README.md#three-ways-to-get-your-money-in) from your bank instead.

## 1. Get a free Plaid account

1. **Create the account** at <https://dashboard.plaid.com/signup> and confirm your email address. The form is written for software developers; fill it in as yourself.
2. **Start the free Trial plan** at <https://dashboard.plaid.com/trial-plan>. It gives you real bank data for up to 10 bank connections, at no cost.

Worth knowing about the Trial plan:

- Plaid offers it to new accounts in the **US and Canada**. Elsewhere you can still try Brooklet with Plaid's test banks (below), or apply to Plaid for full access, or import files.
- It allows **10 connections in total**, and removing a connection does not give the slot back. So connect each bank once, and use **Reconnect** if a sign-in expires rather than removing the bank and adding it again.
- If Plaid's page later asks you to choose a "use case" before it will show any banks, open **Customize > Link** in the Plaid dashboard, pick one, and try again.

## 2. Paste your two keys

Plaid gives every account a **client ID** and a **secret**. Both are on the Keys page: <https://dashboard.plaid.com/developers/keys>.

- Copy the **client_id**.
- Copy the **Production** secret (there is one secret per environment; Sandbox is the one for test banks).

In Brooklet, paste both, tick the countries your banks are in, and press **Check and save**. Brooklet asks Plaid straight away whether the keys are good, so a typo is found here and not at your bank's sign-in page.

The keys are stored on your computer only, in a file only your user account can read (see [Privacy](privacy.md#where-keys-are-kept)). They are never shown again and never leave your computer except in requests to Plaid.

## 3. Connect your bank

Press **Connect a bank**. Plaid's own page opens in your web browser. Choose your bank and sign in there; Brooklet never sees your bank password. When you finish, you are brought back to Brooklet, which saves the connection and fetches your transactions.

Brooklet asks Plaid for up to two years of history. The first batch arrives within seconds; older history can keep arriving for a few minutes.

## More than one bank

Every bank you connect shows up on the **Accounts** page and in the sidebar. Press **Add an account** to connect another. For each one you can:

| | |
|---|---|
| **Refresh** | Ask that bank for anything new, right now. |
| **Update** | Open Plaid's page again to change which of the bank's accounts you share. |
| **Reconnect** | Sign in again when a bank asks for it. The account shows "Needs attention" until you do. Your transactions and categories stay as they are. |
| **Rename** | Call it what you like. |
| **Disconnect** | Remove the bank and its transactions from Brooklet, and tell Plaid to end the connection. |

Press an account in the sidebar to see the chart and the list for that account alone.

Brooklet also asks every bank for anything new when you open it, and about once an hour for as long as it stays open.

## Trying it without a real bank

On the keys step, choose **Test banks** and paste your Plaid **Sandbox** secret instead of the Production one. Plaid's page then offers made-up banks that accept Plaid's published test sign-in (`user_good` / `pass_good`) and return made-up transactions. Sandbox works in every country and needs no Trial plan.

## When something goes wrong

| What you see | What to do |
|---|---|
| "Plaid did not accept these keys" | Copy the client ID again, and check that the secret is the one for the environment you picked (Production for real banks, Sandbox for test banks). |
| "Your client ID does not have access to this API environment" | The Trial plan has not been started on this Plaid account yet. Start it at <https://dashboard.plaid.com/trial-plan>, or switch to Test banks. |
| Plaid's page shows no banks, or an error before the list | Pick a use case under **Customize > Link** in the Plaid dashboard. |
| Your bank is not in the list | Plaid decides which banks are offered. Check that the right countries are ticked; otherwise import a CSV file from that bank. |
| The page did not open | Your browser blocked the new tab. Brooklet shows a link to open it by hand. |
| Plaid says **Success!** and stays there | Close that page and go back to Brooklet: your bank is connected. Brooklet normally closes the page, or comes to the front, by itself. |
| You closed Plaid's page | Nothing was saved. Press **Connect a bank** again. |

## If you already use Plaid's command-line tool

If Plaid's own `plaid` command-line tool is installed on this computer and already has a bank linked, Brooklet notices when it starts and offers the link: the welcome, and **Add an account** later on, show **A bank is already linked on this computer** with a **Use this link** button. Nothing is read until you press it. Once you do, Brooklet reads transactions through the tool, so there are no keys to paste and nothing to connect, and any bank you link with the tool afterwards shows up by itself. The tool keeps the bank's access token to itself. Removing that account in Brooklet only removes it from Brooklet; the link stays in place for the tool, and is offered again under **Add an account**. Set `PLAID_CLI=off` in the environment to stop Brooklet looking for the tool.

## What Plaid costs

The Trial plan is free within its limits. Beyond it, Plaid charges according to its own pricing, on your own Plaid account. Brooklet itself is free and has no part in that.
