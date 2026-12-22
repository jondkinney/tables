## Tables

Tables is a minimal, native spreadsheet app for macOS. It's like Apple Notes for Excel.

- Over 100 of the functions you already know, from `SUM` and `IF` to `XLOOKUP`.
- Currency, percent and date formats, text styles, and cell colors.
- Sorting, filling, and undo.
- CSV import and export.
- Tables kept on your Mac, or in Dropbox, iCloud Drive or any other folder you choose.
- A built-in MCP server, so you can modify tables from Claude or ChatGPT.

Tables is written in Rust with [Rune](https://github.com/anomalyco/rune).

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="assets/screenshot-dark.png">
<img src="assets/screenshot-light.png" width="750" alt="Tables showing a monthly budget">
</picture>
</p>

## Installing Tables

[Download Tables](https://github.com/taylorotwell/tables/releases/latest/download/Tables.zip), unzip it, and move it to your Applications folder. It requires a Mac with Apple silicon.

## Omarchy

This fork of [taylorotwell/tables](https://github.com/taylorotwell/tables) also runs on [Omarchy](https://omarchy.org). It uses the current theme, the system font and the corners of your windows, and an open window changes along when you switch themes. A new font shows after a restart.

<p align="center"><img src="assets/screenshot-omarchy.png" width="750" alt="Tables on Omarchy in the Tokyo Night theme"></p>

You need Rust, which `omarchy install dev-env rust` installs. Then build Tables and add it to the launcher:

```bash
git clone https://github.com/jankeesvw/tables
cd tables
scripts/omarchy-install.sh
```

Run the script again to update, or with `--remove` to uninstall. Your tables are kept.

Shortcuts use Ctrl instead of Command. To add Tables to Claude Code:

```bash
claude mcp add --scope user tables -- ~/.local/bin/tables mcp
```

## Connecting Your Agents

Tables speaks [MCP](https://modelcontextprotocol.io), so an agent can read, create and edit your tables while you watch. Command-Z takes back an agent's edits one step at a time, and agents can't delete a table.

To add Tables to Claude Code:

```bash
claude mcp add --scope user tables -- /Applications/Tables.app/Contents/MacOS/Tables mcp
```

To add Tables to Codex:

```bash
codex mcp add tables -- /Applications/Tables.app/Contents/MacOS/Tables mcp
```

Then ask for something like "Make a table comparing these three quotes". Tables opens by itself if it is closed.
