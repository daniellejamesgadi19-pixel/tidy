# tidy

A fast, safe terminal file organizer written in Rust.

Point it at a messy directory and it sorts files into subfolders by type —
or by modification date — with a preview mode so nothing moves until you say so.

## Features

- **Categories** — Images, Documents, Videos, Audio, Archives, Code, Other
- **By date** — `--by-date` sorts into `YYYY/MM` folders based on file modification time
- **Preview first** — `preview` command and `--dry-run` show the plan without touching anything
- **Never overwrites** — name collisions get `-1`, `-2`, … suffixes
- **Safe by default** — skips hidden files and only touches the top level of the directory

## Install

Requires [Rust](https://rustup.rs):

```sh
git clone https://github.com/daniellejamesgadi19-pixel/tidy.git
cd tidy
cargo install --path .
```

## Usage

```sh
# See what would move, change nothing
tidy preview ~/Downloads

# Sort into category folders
tidy organize ~/Downloads

# Preview a by-date sort
tidy preview ~/Pictures --by-date

# Actually organize by date (2024/06/... folders)
tidy organize ~/Pictures --by-date
```

`preview` and `organize` both take an optional directory (defaults to the
current one), and `organize` accepts `--dry-run`.

## License

MIT
