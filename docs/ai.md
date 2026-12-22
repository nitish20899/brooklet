# The AI assistant

The assistant is optional. Everything else in Brooklet works without it. When you turn it on, it can:

- **Answer questions** about your money in the Ask AI panel: where it went, how two months compare, which subscriptions you pay for.
- **Make changes for you**, such as recategorising transactions, creating a category, adding a rule, renaming a transaction, correcting its date or amount, removing a duplicate or setting a budget. It only ever *proposes* them: you see the list, untick what you do not want, and press Apply.
- **Suggest budgets** from your category totals. The setup guide offers this too, going by your last two whole months.
- **File new merchants** into categories as transactions arrive.

You choose who runs the model. The setup guide asks once, after your first transactions are in, and **No thanks** is a fine answer; you can choose, change or switch it off at any time in **Settings > AI**. Until you choose, no AI is used.

## Providers

| Provider | Where it runs | What you need |
|---|---|---|
| **Ollama** | On your computer | [Ollama](https://ollama.com/download) installed, and at least one model downloaded |
| **LM Studio** | On your computer | [LM Studio](https://lmstudio.ai) with its local server started |
| **Anthropic (Claude)** | Anthropic's cloud | An Anthropic API key |
| **OpenAI** | OpenAI's cloud | An OpenAI API key |
| **Google Gemini** | Google's cloud | A Google AI Studio key |
| **OpenRouter** | Many companies' models behind one account | An OpenRouter key |
| **Other (OpenAI-compatible)** | Wherever you point it | The address of any server that speaks the OpenAI chat format (Groq, Mistral, llama.cpp, vLLM and others), and its key if it needs one |
| **Antigravity command-line tool** | Google's cloud | The tool installed and signed in on this computer. Offered only when Brooklet finds it, and used only if you choose it. It is run with its file, command and web access switched off. |

Pick a provider, fill in what it asks for, and press **Save and check**. Brooklet lists the provider's models; choose one for your questions and, if you like, a smaller and quicker one for filing merchants.

While you are choosing, the setup guide asks your own computer whether Ollama or LM Studio is running, so it can say so. That question goes no further than your computer.

### Running it on your own computer

With Ollama or LM Studio, nothing you ask and nothing about your money leaves your computer.

1. Install [Ollama](https://ollama.com/download) and download a model, for example with `ollama pull` followed by the model's name. Ollama's site lists what is available.
2. In Brooklet, choose **Ollama** in Settings > AI and press **Save and check**.

Some honest expectations: a local model is slower than a cloud one and reads less at once. Brooklet gives a local model your newest 300 transactions in full, plus monthly totals for everything, and asks Ollama for a context window large enough to hold them. Larger models answer noticeably better than small ones; a small model is usually fine for filing merchants.

### Anthropic

Paste an API key from the [Claude Console](https://platform.claude.com). When you run Brooklet from its source you can also leave the key empty: Anthropic's SDK then uses a sign-in made with `ant auth login`, or an `ANTHROPIC_API_KEY` in the environment. (If you also use Claude Code and it warns that its own login is expiring, run `/login` there first; otherwise Claude Code can switch over to the `ant` sign-in.)

Brooklet uses Anthropic's official Rust SDK, streams the answer, marks the long first part of each request for prompt caching so follow-up questions cost a fraction of the first, and lets you choose the thinking effort per question.

## Telling it about yourself

**Settings > AI > What the AI should know** is a box for anything you would tell a new bookkeeper, in your own words:

> I am paid on the 15th and on the last day of the month.
> Anything from the farm stand is groceries, not shopping.
> I am saving for a trip in the spring, so be strict about restaurants.

What you write is added to every question, every budget suggestion and every filing of a new merchant. It goes wherever the rest of the request goes: nowhere, with a local model; to your provider, with a cloud one.

For something that must always be filed one way, a [rule](#rules-and-the-assistant) is firmer than a note: rules are applied by the app itself, not by the model.

## Rewording its instructions (Advanced)

Under **Advanced** in the same place are the instructions Brooklet gives the model for each of its three jobs: answering your questions, filing new merchants, and suggesting budgets. You can reword any of them: ask for shorter answers, another language, a stricter eye on eating out, a different way of working out a budget.

Three things stay the app's own whatever you write, and are added after your text:

- the rule that the model may not use tools, read files, run commands or browse;
- your figures;
- the exact shape of the reply that Brooklet reads.

So rewording cannot break the app or give the model powers it did not have. An empty box, or **Go back to the app's wording**, restores the original.

## Rules and the assistant

A rule (**Settings > Rules**) files every transaction whose description contains some text under a category you choose, now and as new ones arrive. Rules come before the AI: a merchant one of your rules covers is never sent for filing at all. You can ask the assistant to make one ("always file the farm stand under groceries"); like any other change, it proposes the rule and you approve it.

The order a category is decided in: your own pick for a transaction or merchant, then your rules, then the AI, then the category your bank sent, then Brooklet's built-in keywords.

## What is sent, and when

Nothing is sent until you use the assistant, and then only to the provider you chose:

- **A question in Ask AI** sends your question, your rules, and your transactions: date, amount, category, account name and description. Cloud providers get up to your newest 1,500 transactions; local ones your newest 300. Monthly totals cover the rest.
- **Suggest budgets** sends your category totals for each month. No merchants and no single transactions. In the setup guide it sends the last two whole months only, and it is asked as soon as you reach that step with AI on.
- **Filing new merchants** sends each new merchant's description and latest amount, with some of your existing merchant names and their categories as examples.

What you wrote under *What the AI should know* goes with each of the three. Your keys, account numbers and bank tokens are never part of any of this.

## What it can and cannot do

The model is given no tools. It cannot read files, browse, or change anything by itself. When it wants to change something it writes a list of proposed changes; Brooklet checks each one against your data, drops any that do not make sense, and shows you the rest to approve.

The one thing applied without asking each time is the filing of a merchant Brooklet has never seen. Those are marked **AI** in the list, each can be undone from the **AI filing** menu, and a category you choose yourself always wins. Turn it off in Settings > AI if you would rather file everything yourself.

## Choosing a model

- **For questions**, use the most capable model you are comfortable paying for or waiting for.
- **For filing merchants**, a small, quick model is enough. Brooklet suggests one when the provider's list makes the choice obvious.
- **Thinking effort**, where a model offers it, is in the Ask AI panel. Higher effort is slower and costs more; "Low" is plenty for most questions.

What a question costs is between you and your provider. Brooklet shows the model and the time each answer took.
