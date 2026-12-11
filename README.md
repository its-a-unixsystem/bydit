# Bydit - Reddit Data Exporter

Bydit lists your Reddit posts and comments, filters them by score, age, or subreddit, and exports them. You can also review and change selected items in a terminal.

## Setup

1.  **Clone the repository (if applicable) or download the source code.**
2.  **Create a Reddit Application:**
    *   Go to [Reddit's app preferences](https://www.reddit.com/prefs/apps).
    *   Click "are you a developer? create an app..."
    *   Fill in the details:
        *   **name:** (e.g., `ByditApp`)
        *   **type:** select `script`
        *   **description:** (e.g., `App to export my Reddit data`)
        *   **about url:** (can be blank or your profile URL)
        *   **redirect uri:** (e.g., `http://localhost:8080` - this won't be actively used by Bydit but is required by Reddit)
    *   Click "create app".
    *   Note down the **client ID** (shown under your app's name) and the **client secret**.
3.  **Configure Bydit:**
    *   In the root directory of the Bydit project, create a file named `config.toml`.
    *   Add your Reddit API credentials and login information to `config.toml`:

        ```toml
        user_agent = "YOUR_CUSTOM_USER_AGENT_STRING"  # e.g., ByditApp/1.0 by YourUsername
        client_id = "YOUR_REDDIT_APP_CLIENT_ID"      # Found in your Reddit app settings
        client_secret = "YOUR_REDDIT_APP_CLIENT_SECRET"# Found in your Reddit app settings
        username = "YOUR_REDDIT_USERNAME"
        password = "YOUR_REDDIT_PASSWORD"
        ```

        **Important:** Replace the placeholder values with your actual credentials. The `user_agent` should be a unique string that describes your script, including your username if possible (e.g., `Bydit/1.0 by u/YourUsername`).

### Configuration file locations

Bydit searches for `config.toml` in this order:

- Current directory: `./config.toml`
- XDG config: `$XDG_CONFIG_HOME/bydit/config.toml` or `~/.config/bydit/config.toml`
- XDG data: `$XDG_DATA_HOME/bydit/config.toml` or `~/.local/share/bydit/config.toml`

When installed as `/usr/bin/bydit`, place your `config.toml` in either your working directory, `~/.config/bydit/`, or `~/.local/share/bydit/`.

Enable `--debug` to print the resolved path when a config is found, or the list of searched paths if not found.

## Building and Running

1.  Navigate to the project's root directory in your terminal.
2.  Build the application:
    ```bash
    cargo build
    ```
3.  Run the application:
    ```bash
    cargo run -- [OPTIONS]
    ```
    Or, after building, run the executable directly:
    ```bash
    ./target/debug/bydit [OPTIONS]
    ```
    For a release build (optimized):
    ```bash
    cargo build --release
    ./target/release/bydit [OPTIONS]
    ```

## Command-Line Options

Bydit accepts the following command-line options:

*   `-s, --subreddit <SUBREDDIT>`: Optional. Filter results by specific subreddit name(s). Accepts comma-separated list (e.g., `rust,programming,coding`). If not provided, items from all subreddits will be fetched.
*   `-x, --exclude-subreddit <SUBREDDIT>`: Optional. Exclude results from specific subreddit name(s). Accepts comma-separated list (e.g., `spam,test,offtopic`). Can be combined with `--subreddit`.
*   `-m, --min-score <MIN_SCORE>`: Optional. Filter results to include only items with at least this many upvotes. If not provided, all items are included regardless of score.
*   `-M, --max-score <MAX_SCORE>`: Optional. Filter results to exclude items with scores at or above this threshold (i.e., keep only items with scores below this value). Can be negative. If not provided, no upper score limit is applied.
*   `--min-age <AGE>`: Optional. Filter results to include only items older than the specified age. Accepts human-readable durations (e.g., `1 week`, `2 years`, `30 days`) or specific dates (e.g., `2024-01-15`, `2024-01-15T10:30:00`). If not provided, no minimum age limit is applied.
*   `--max-age <AGE>`: Optional. Filter results to include only items newer than the specified age. Accepts human-readable durations (e.g., `1 week`, `2 years`, `30 days`) or specific dates (e.g., `2024-01-15`, `2024-01-15T10:30:00`). If not provided, no maximum age limit is applied.
*   `-p, --post-title <TITLE>`: Optional. Filter comments by the title of the post they belong to (case-insensitive substring match). Useful for finding comments on posts with specific titles like `[deleted by user]`. Only applies to comments.
*   `-i, --item-type <ITEM_TYPE>`: Optional. Specify the type of items to fetch. Valid values are:
    *   `posts`: Fetch only submitted posts.
    *   `comments`: Fetch only comments.
    *   `both`: Fetch both posts and comments.
    If not provided, defaults to fetching `both`.
*   `--debug`: Optional. Enable verbose debug logging to the console.
*   `-h, --help`: Display help information.
*   `-V, --version`: Display version information.
*   `--overwrite <TEXT>`: Replace the text of each target. If you also pass `--delete`, Bydit overwrites each item before it deletes that item.
*   `--delete`: Delete the target items from Reddit.
*   `-I, --interactive`: Browse, filter, and check items in a terminal. Without a write flag, this mode only browses.
*   `--json`: List items as a JSON array with full Reddit IDs in the `id` field.
*   `--ids <ID,ID,...>`: Change only these full Reddit IDs. Use this option with `--overwrite` or `--delete`, without other filters.

## Output Format

The application outputs data in CSV format to standard output. The CSV header is:

`Type,Subreddit,Title,Content,Upvotes,NumComments,Permalink,TimestampUTC`

*   **Type**: "Post" or "Comment".
*   **Subreddit**: The subreddit the item belongs to (e.g., `r/learnrust`).
*   **Title**: The title of the post. For comments, this is the title of the post the comment belongs to.
*   **Content**: The self-text of the post or the body of the comment. Newlines within the content are escaped as `\n`.
*   **Upvotes**: The number of upvotes for the item.
*   **NumComments**: The number of comments on a post. For comments, this field will be 0.
*   **Permalink**: A relative URL to the item on Reddit (e.g., `/r/rust/comments/xxxxxx/title/yyyyyy/`).
*   **TimestampUTC**: The UTC timestamp of when the item was created.

## Example Usage

### Filtering by Subreddit

Fetch all posts and comments from the `rust` subreddit with a minimum score of 10:
```bash
bydit -s rust -m 10
```

Fetch posts and comments from multiple subreddits:
```bash
bydit -s rust,programming,coding
```

Exclude posts and comments from specific subreddits:
```bash
bydit -x spam,test,offtopic
```

Combine include and exclude filters (fetch from rust and programming, but exclude rust_gaming):
```bash
bydit -s rust,programming -x rust_gaming
```

### Filtering by Score

Fetch posts and comments with scores between 5 and 100 (inclusive of 5, exclusive of 100):
```bash
bydit -m 5 -M 100
```

### Filtering by Item Type

Fetch only your comments from all subreddits:
```bash
bydit --item-type comments
```

### Filtering by Age

Fetch posts older than 1 year:
```bash
bydit --item-type posts --min-age "1 year"
```

Fetch comments from the last 30 days:
```bash
bydit --item-type comments --max-age "30 days"
```

Fetch posts between 6 months and 1 year old:
```bash
bydit --item-type posts --min-age "1 year" --max-age "6 months"
```

Fetch posts created after a specific date:
```bash
bydit --item-type posts --max-age "2024-01-15"
```

Fetch posts created before a specific date:
```bash
bydit --item-type posts --min-age "2024-06-01"
```

### Filtering by Post Title

Fetch comments on posts with "[deleted by user]" in the title:
```bash
bydit --item-type comments --post-title "[deleted by user]"
```

### Exporting Data

Fetch all your posts and comments and save to a file:
```bash
bydit > my_reddit_data.csv
```

### Modifying and Deleting Content

Use interactive mode to choose which items to change:

```bash
bydit --interactive --item-type comments --min-age "2 months" -M 10 --overwrite "..." --delete
```

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the cursor. |
| `Space` | Toggle the current checkbox. |
| `a` / `i` | Check all shown items or invert the shown checkboxes. |
| `/` | Filter by subreddit, title, body, or ID. |
| `Enter` | Open details and show the permalink. In details, use `o` to open the link and `Esc` to go back. |
| `r` or `Ctrl+Enter` | Review all checked items, including items hidden by the filter. |
| `y` | Apply the action from the review screen. |
| `q` | Quit without making changes. |

If Reddit rejects an overwrite, Bydit does not delete that item. If any change fails, Bydit exits with a nonzero status.

If Reddit gives a wait time of up to one minute, Bydit pauses and retries only the rejected request. It stops the batch if three retries fail or if Reddit gives no usable wait time.

#### From a script

Without `--interactive`, Bydit never prompts. If a script uses `--overwrite` or `--delete`, the script must ask for approval before it runs that command. Remove `--yes` from existing calls. That option no longer exists.

Use `--json` to show the matching items. After approval, pass their full IDs to `--ids`. Bydit does not run the filters again.

```bash
bydit --item-type comments --min-age "2 months" -M 10 --json
# Review the output and use the IDs you approved.
bydit --ids t1_abc,t1_def --overwrite "..." --delete
```

## Arch Package Build

- **Install prerequisites**: `sudo pacman -S --needed base-devel git rust` ensures the system has the Arch packaging toolchain and Rust compiler.
- **Build and install**: Run `cd packaging/arch && makepkg -si` from the repo root to create and install the `bydit` binary via the `PKGBUILD` recipe.
- **Configuration**: Place `config.toml` in your working directory, or under `~/.config/bydit/` or `~/.local/share/bydit/`, so `/usr/bin/bydit` can load your Reddit credentials after installation.
- **Installed files**: The package places the executable in `/usr/bin/bydit` and documentation in `/usr/share/doc/bydit/README.md`. Publish `PKGBUILD` and `.SRCINFO` unchanged if submitting to the AUR.

## Debian Package Build

- **Install prerequisites**: `sudo apt install --no-install-recommends build-essential debhelper cargo rustc pkg-config libssl-dev` provides dpkg tooling, Rust, and OpenSSL headers.
- **Build**: `cd packaging/deb && dpkg-buildpackage -us -uc` fetches crates, compiles `bydit`, runs the smoke tests, and emits `../bydit_1.0.1-1_amd64.deb`.
- **Install**: `sudo dpkg -i ../bydit_1.0.1-1_amd64.deb` places `/usr/bin/bydit` and `/usr/share/doc/bydit/README.md` onto the system.
- **Configuration**: Place `config.toml` in your working directory, or under `~/.config/bydit/` or `~/.local/share/bydit/`, for `/usr/bin/bydit` to locate it.

## RPM Package Build

- **Install prerequisites**: `sudo dnf install rpmdevtools rust cargo rust-packaging pkgconf-pkg-config openssl-devel` sets up the Fedora/RHEL toolchain plus OpenSSL headers.
- **Stage sources**: Run `rpmdev-setuptree` once, then `git archive --format=tar.gz --output=$HOME/rpmbuild/SOURCES/bydit-1.0.1.tar.gz --prefix=bydit-1.0.1/ HEAD` from the repo root so the tarball referenced by `packaging/rpm/bydit.spec` exists.
- **Build**: Execute `rpmbuild -ba packaging/rpm/bydit.spec` to compile, test, and create the RPMs under `~/rpmbuild/{RPMS,SRPMS}`.
- **Install**: `sudo dnf install ~/rpmbuild/RPMS/x86_64/bydit-1.0.1-1*.rpm` installs `/usr/bin/bydit` plus `/usr/share/doc/bydit/README.md`. Place `config.toml` in your working directory, or under `~/.config/bydit/` or `~/.local/share/bydit/`, for Reddit authentication.

## License

MIT
