# nuah-plugins

First-party plugins for [Nuah](https://github.com/addaui/nuah): one crate per plugin, each pinned to a tagged
Nuah release. Nuah never depends on this repository; a product adds the crates it wants.

| Crate | Plugin | What it is |
|---|---|---|
| `nuah-prefs` | `prefs` | per-person preferences; other plugins declare theirs |
| `nuah-appearance` | `appearance`, `theme-*` | token schema, personal overrides, theme presets |
| `nuah-metric-prometheus` | `metric-prometheus` | Prometheus scrape endpoint on its own port |
| `nuah-files` | `files`, `files-db` | Each person's own files of any type, in pieces behind `files.store`; the first provider keeps them in the database |
| `nuah-docs` | `docs` | Documents of a project the product keeps: drafts, versions and an approval that is for exactly the draft shown |
| `nuah-proposals` | `proposals` | Ideas of a project the product keeps: drafts, what was handed in, and an answer that is for exactly that |
| `nuah-tasks` | `tasks` | Tasks of a project the product keeps: columns, order, subtasks, labels and notes, with no screen of its own |
| `nuah-templates` | `templates` | A person's templates: drafts, versions and a lock; each kind is filled in by a plugin of its own (`templates.kind`) |
| `nuah-templates-html` | `templates-html` | Templates that are one HTML page: the data goes in, one file that opens without a network comes out |
| `nuah-templates-json-render` | `templates-json-render` | Templates that are a form described in JSON (the format of json-render, narrowed): only known parts, checked, with which answers fit |
| `nuah-actions` | `actions` | One list of things that can be done, filled by any plugin at the point `actions.action`, and a history of what was done for a person |
| `nuah-schedule` | `schedule` | Does one of those things at a time a person sets, by the clock of their city |
| `nuah-access` | `access` | One question for every plugin: may this person see, change, share or manage this item? Whoever keeps the item answers (`access.item`) |
| `nuah-comments` | `comments` | Comments and answers on anything; who may see the item reads them, who may change it writes them |
| `nuah-activity` | `activity` | One feed about any item, newest first: its comments, its history and what other plugins tell (`activity.source`) |
| `nuah-sharing` | `sharing` | Share any item by a link: anyone, a PIN, people with an account, or named people (`sharing.item`) |
| `nuah-export` | `exports` | Any item as one document, each plugin handing over its own part (`exports.part`) |
| `nuah-connections` | `connections` | The services a person connected, in one list; each kind keeps its own key (`connections.kind`) |
| `nuah-connection-web-address` | `connection-web-address` | A web address with an optional key, as a connection |
| `nuah-github` | `github` | Read your repositories, files, issues and pull requests at GitHub, with a token of your own |
| `nuah-github-app` | `githubapp` | Sign in to GitHub with a button, and give the plugin that sends a pass for one repository |
| `nuah-telegram` | `telegram` | One Telegram bot of your own: it tells you things and passes on what you write to it |
| `nuah-usage` | `usage, budgets` | What was used of anything, and limits that stop spending; two plugins |
| `nuah-websearch` | `websearch` | Ask the web, get links, from the providers an administrator chose (`websearch.provider`); Tavily, Brave, Exa and Parallel as plugins |
| `nuah-ai-accounts` | `aiaccounts` | AI accounts, shared or private, and one way to ask a model, whole or as it is written (`aiaccounts.vendor`, `aiaccounts.follower`); Anthropic, Gemini, OpenRouter, OpenCode Go and services that speak a known format |
| `nuah-pictures` | `pictures, studio` | Make a picture (`pictures.maker`), and a studio that keeps pictures and their versions |
| `nuah-speech` | `speak, transcribe` | Read text aloud (`speak.voice`), and turn speech into text (`transcribe.engine`); two plugins |
| `nuah-history` | `history` | What happened to any item, by whom and when; plugins say which events count (`history.event`) and who may read (`history.item`) |
| `nuah-triggers` | `triggers` | Does one of those things when something happens; plugins offer what can happen at the point `triggers.event` |
| `nuah-avatars` | `avatars` | Each person's saved avatars and the point `avatars.generator`; a Face draws them with `packages/avatar-engine` |
| `nuah-avatar-*` | `avatar-*` | Avatar generators: pixel bots, spirit orbs, your own picture, scene packs, 3D characters |
| `nuah-brands` | `brands` | Logos of services a person may connect, fetched once from a pinned release and kept |
| `nuah-egress` | `egress` | Who may go where on the internet: a way out for one room, to named addresses only; `nuah-gate` is the small program that keeps to it |
| `nuah-walls` | `walls` | Closed rooms for foreign code, whichever wall there is (`walls.wall`) |
| `nuah-wall-light` | `wall-light` | The light wall: `hand`, a small program that starts code behind Linux's own locks |
| `nuah-runtimes` | `runtimes` | The languages foreign code can be written in; each is a plugin of its own (`runtimes.runtime`) |
| `nuah-runtime-python` | `runtime-python` | Python, with packages from the Python Package Index |
| `nuah-runtime-node` | `runtime-node` | Node, with packages from npm |
| `nuah-package-store` | `packages` | Fetches a set of packages once, keeps it while it is used, clears it |
| `nuah-run-limits` | `limits` | A line for work: how much goes on at once, and for one person |
| `nuah-code-runs` | `code_runs` | Runs code once behind a wall; keeps the answer, deletes the code |
| `nuah-lambdas` | `lambdas` | Keeps code that is needed again: called by name, with versions, exact packages and a lock |
| `nuah-service-secrets` | `service_secrets` | Keeps your keys of other services, sealed, each for one address; `nuah-gate` puts one in on the way out, so code never sees it |
| `nuah-code-editor` | `code_editor` | The place for an editor for code in a page (`code_editor.editor`); a page finds it with `packages/code-editor` |
| `nuah-monaco` | `monaco` | Monaco, the editor of VS Code, for that place: write code, and compare two texts |
| `nuah-remote-code` | `remote_code` | A Runner for the code of pages: it runs at another Nuah instance, with each person's own key. Switch on this or `nuah-python`, one for each language |
| `nuah-remote-lambdas` | `remote_lambdas` | Calls the lambdas a person keeps at another Nuah instance, with their own key: listed, called, and offered to schedules and rules. A yes to one is for what it reached then |
| `registry` | | generates `registry.json`, the index of the above |

```toml
[workspace.dependencies]
nuah-appearance = { git = "https://github.com/addaui/nuah-plugins", tag = "v0.1.0" }
```

```bash
cargo test --workspace
cargo run -p registry > registry.json
```

## License

[Apache License 2.0](LICENSE), the same as Nuah. To contribute, see [CONTRIBUTING.md](CONTRIBUTING.md).

## TODO

- [ ] Publish the documentation
- [ ] `nuah-ui`: the framework-free package that turns tokens into CSS and draws the customizer panel
- [ ] OTLP adapter for logs, traces, metrics and heartbeats
- [ ] Postgres database adapter
- [ ] Backup targets
- [ ] Publish the conformance suite for third-party adapters
- [ ] CI matrix against the oldest and newest supported Nuah tags
