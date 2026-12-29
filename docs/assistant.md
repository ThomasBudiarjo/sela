# Assistant (M6-01)

A chat panel whose AI agent does what the operator asks: find and add songs,
format them, build the Schedule, show things in Preview and Live. It runs on
the operator's own API key (BYOK) with any provider. EasyWorship has no such
feature: this is a Sela addition, off until a provider is set up.

Owner decisions (2026-12-28): any AI provider; web and lyrics search; the agent
may use everything in Sela without permission prompts; a network library is
allowed; the agent works like Zed's, the panel looks like the rest of Sela.

## Parts

| Part | Code | Runs on |
| --- | --- | --- |
| Providers, settings | `src/assistant/provider.rs` | - |
| Protocols | `src/assistant/wire.rs` | agent thread |
| Agent loop | `src/assistant/agent.rs` | `sela-assistant`, one thread per turn |
| Song, theme and web tools | `library.rs`, `web.rs` | agent thread, own library connection |
| Window tools | `src/operator/assistant/screen.rs` | UI, one step per poll |
| Saved chats | `src/assistant/threads.rs` | background |
| Panel | `src/operator/assistant.rs` | UI |

Nothing on the UI or render path waits for the network. Window tools call the
same functions as the mouse and keyboard, so cues are prepared, ordered and
acknowledged as usual, and a tool answers only once Preview and Live settled.

## Providers

Two protocols cover them: Anthropic Messages, and OpenAI-style Chat Completions
for OpenAI, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI, Ollama, LM Studio
and any other address. Each reply is kept as the provider sent it and replayed
to the same address, because signed reasoning cannot be rebuilt; another
provider gets its text and tool calls. Requests carry no optional parameters
such as effort or token usage: a model that does not know one would refuse.

`List models` asks the provider, so model names are not built in, except
`claude-opus-5-6` as the first choice for Anthropic. Anthropic's server-side
model fallback after a refusal is not used: the operator chose the model.

## What follows Zed

Studied in `zed-industries/zed` at `a846890` (the pinned GPUI revision) and
`653d9b9` (main, 2026-12-25), all GPL-3.0-or-later; no code was copied:
`crates/agent/src/thread.rs`, `crates/agent/src/tools/`,
`crates/language_models/src/provider/`, `crates/agent_ui/src/conversation_view/`
and `docs/src/ai/`.

- The model is read again before every request.
- Refusals that may pass (408, 409, 429, 5xx) are tried again four times, from
  5 s doubling, or after the provider's `Retry-After`. No connection: three
  times. A broken answer keeps its text and goes on with "Continue where you
  left off."
- Tool errors go back to the model as results. Stop answers open calls with
  "Tool canceled by user", so the chat can go on.
- A message sent during a turn waits; **Send now** ends the turn at the next
  step.
- Long chats are summarized: near 100,000 tokens (estimated from the bytes) or
  when the provider says that the window is full.
- Every tool is allowed (Zed's "always allow"), as the owner asked.

Different from Zed: tools of one reply run in order, since a later one may build
on an earlier one. Not built: external agents over ACP, MCP servers, images in
messages, checkpoints, subagents.

## Tools

- Library: `search_songs`, `get_song`, `save_song`, `import_lyrics`,
  `format_songs`, `delete_songs`, `list_themes`, `save_theme`, `delete_theme`,
  `set_theme`.
- Web: `search_lyrics` and `get_lyrics` (LRCLIB, no key), `fetch_url`, and
  `web_search` (Brave Search with the operator's key; Claude uses Anthropic's
  own search when there is none).
- Window: `get_state`, `schedule_add`, `schedule_edit`,
  `update_schedule_songs`, `schedule_file`, `show_in_preview`, `go_live`,
  `live_slide`, `set_output`, `show_scripture`, and `list_commands` with
  `run_command` for every other menu command and button.

`import_lyrics` saves a found text without passing it through the model, which
is exact and saves tokens.

## Safety without prompts

- Every tool call is shown with its input and result, and Stop is always there.
- What a model does wrong: a song edit is a new revision and schedules keep
  their copy. **A deleted song cannot be brought back** except from a backup.
- Text from the web is untrusted. The instructions tell the model to treat it
  as material, but a page could still talk a model into using a tool. With no
  prompts this risk is accepted by the owner; `fetch_url` refuses addresses on
  this computer and the local network.
- The instructions say to act on Live only when asked. That is guidance to the
  model, not a lock.

## Privacy

- No request is made until the operator sends a message or lists models.
- The provider receives the chat and whatever its tools read: titles, lyrics,
  the Schedule with the notes of its items, file paths of schedules.
- Keys are in the system's credential store (Windows Credential Manager),
  under the provider and the server's host name, so a key is never sent to
  another server. They are pasted, never shown (only the last four characters),
  sent without redirects, and refused over plain http to a public host.
- `<profile>/assistant.json` holds the provider, address and model;
  `<profile>/Assistant/` the last 50 chats. Neither is in a backup or a
  support report.

Lyrics and rights: finding a text online gives no right to show it. The
assistant fills in authors and copyright where a source has them.

## Limits and open points

- Untested with a paid provider: only the protocol tests, a local stand-in and
  the refusal of a wrong key by Anthropic and OpenAI were run.
- The tool names in the panel are English in both languages.
- Images and videos as backgrounds are kept but cannot be chosen by a tool.

## Checks

`cargo test --lib assistant`, `cargo test --bin sela tests::assistant`,
`cargo test --lib live_services -- --ignored` (internet, no key) and
`python scripts/assistant-windows.py` (hidden desktop, local stand-in).
