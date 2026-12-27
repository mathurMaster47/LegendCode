# Legend Code

Our own VS Code-like IDE, written in Rust with egui (same stack as Legend
terminal / Legend Type). Light, fast, compiles in about a minute, and
everything is customizable in the UI.

## Style

Settings (Ctrl+,) -> Editor -> Style: **Modern layered** (default, opaque
floating cards) or **Liquid glass** (translucent frosted panels over a
soft colour backdrop, glossy edges, bigger rounding).

## Panels that go anywhere

Explorer, Workspace, AI, Terminal, Output and Plugins panels can each be:

- docked **left, right, top or bottom**
- **floating** as their own draggable/resizable window
- **hidden**

Use the < > ^ v [] x buttons in any panel header, the View menu, or
Settings (Ctrl+,) → Layout. Drag panel edges to resize. The whole layout —
docks, sizes, floating positions — is saved and restored next launch.

## AI (Groq / Gemini / Ollama / Hugging Face / custom)

- **Autocomplete as you type** (fast model): suggestion appears in the AI
  panel, **Tab** inserts, **Esc** dismisses. Ctrl+Space asks on demand.
- **Chat** (big model) with Explain file / Fix-improve buttons.
- Provider switch in Settings -> AI:
  - **Groq** (default): chat `openai/gpt-oss-120b`, autocomplete
    `openai/gpt-oss-20b` (the old Llama models were shut down by Groq for
    free/developer tiers; saved configs naming them migrate automatically)
  - **Gemini**: `gemini-3.8-flash` / `gemini-3.1-flash-lite`
  - **Ollama** (local, `http://localhost:11434`, no key, your model)
  - **Hugging Face** router: token + model (e.g. `openai/gpt-oss-120b`)
  - **Custom**: any OpenAI-compatible base URL + key + model
    (OpenAI, OpenRouter, ...)
- Keys: set them in Settings -> AI, or they are read from environment
  variables / `~/.config/la-discoteca.env` where that applies.
  Keys are never printed.
- **Big files**: like Copilot, the whole file is never sent. Autocomplete
  sends ~100 lines before and 20 after the cursor; chat / Explain /
  Fix sends a cached outline (definitions with line numbers) plus the
  sections most relevant to your question and cursor. Every request is
  trimmed to a per-provider input-token cap (Groq tightest, then
  Ollama/Hugging Face/custom/Gemini), oldest chat history first, so big
  files no longer blow the provider limit.

## Plugins

Folder-based, no build step. Drop a folder into
`~/.config/legend-code/plugins/` containing a `plugin.txt` manifest and
your script:

```ini
name=Word Count
description=Counts lines, words and characters in the current file
version=1.0.0
command=python3 {plugin_dir}/word_count.py {file}
on_save=false
```

Placeholders: `{file}` `{dir}` `{name}` `{workspace}` `{plugin_dir}`.
Environment: `LEGEND_FILE`, `LEGEND_DIR`, `LEGEND_WORKSPACE`,
`LEGEND_PLUGIN_DIR`. Output goes to the Output panel. `on_save=true`
plugins run after every save.

Enable/disable and run plugins from the Plugins panel (View → Plugins) or
the Plugins menu. Three examples are installed on first run (Word Count,
TODO Finder, Git Status) and also live in `examples/` in this repo.

## Editor

Tabs, file explorer tree, workspace folder, integrated terminal (shell,
history), run output, syntax highlighting + run for Python, JS, TS, HTML,
CSS, Rust, C, C++, Shell, JSON, Markdown, Java, Go, Ruby, PHP, Lua, SQL,
YAML, TOML, XML and more. Find/replace, go to line, toggle comment,
duplicate line, word wrap option, line numbers, 6 themes + every colour
individually, font size/file, tab width, per-language run commands.

All keybindings are rebindable in Settings → Keybindings. Defaults include
Ctrl+S save, Ctrl+X cut, Ctrl+Q quit, Ctrl+R / F5 run, Ctrl+O open,
Ctrl+Shift+O open folder, Ctrl+B explorer, Ctrl+Alt+A AI, Ctrl+` terminal,
Ctrl+Space autocomplete, Ctrl+U update.

## Update

Ctrl+U checks `mathurMaster47/LegendCode` for a newer `VERSION`, downloads
the source, rebuilds with Cargo and replaces the binary. Quit and reopen
after updating.

## Build

```sh
cargo build --release
./target/release/legend-code
```

Config lives in `~/.config/legend-code/config.txt` (mode 600).

Modern layered look: panels/editor float as rounded cards with gaps and
subtle borders over a darker base - depth from colour layers only, no
shadows, no glass. Applies to every theme.
