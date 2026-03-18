# Terminal Dashboard

A TUI dashboard built with Ratatui (Rust) showing:
- **GitHub Notifications** — live feed from your account
- **System Stats** — per-core CPU usage + memory
- **Quick Notes** — saved to `~/dashboard_notes.md`
- **Graduation Countdown** — days until the big day

## Setup

```bash
# Set your GitHub token (needs 'notifications' scope)
export GITHUB_TOKEN=your_token_here

# Run
cargo run

# Or build release binary
cargo build --release
./target/release/dashboard
```

## Keybindings

| Key | Action |
|-----|--------|
| `Tab` | Switch pane |
| `r` | Refresh data |
| `j/k` or `↑/↓` | Scroll GitHub list |
| `i` | Add note (in Notes pane) |
| `d` | Delete selected note |
| `q` / `Ctrl+C` | Quit |

## Config

Edit `src/main.rs` and update `GRADUATION_DATE` to your actual graduation date.
