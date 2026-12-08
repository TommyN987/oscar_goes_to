# Try the app locally

How to run The Gold Ballot on your machine, sign in without Google, put the season in each of its phases,
move the clock past the lock, and see every page.
The tools to install are in the [README](../README.md#run-it-locally).
Every command and snippet here was run against `just dev` on 2026-12-08.

## 1. Start it

```sh
just dev
```

- The app is at <http://localhost:5173>. The Vite dev server reloads the frontend and sends `/api` to the backend.
- The backend listens on <http://localhost:8080>, and restarts when Rust code changes.
- `just dev` first starts Postgres and Grafana in Docker (`just up`). Grafana is at <http://localhost:3000>.

To stop the backend on its own, as section 6 does, run the two halves in two terminals instead:

```sh
just dev-backend    # terminal 1: the API on port 8080
just dev-frontend   # terminal 2: the app on port 5173
```

**Admins.** Nobody is an admin unless the backend is told so. List the emails, comma-separated:

```sh
ADMIN_EMAILS=admin@example.com just dev
```

**Data.** The local Postgres keeps its data only while its container exists.
`just down` stops the services and discards everything: seasons, players, picks.
The next `just dev` starts with an empty database.

## 2. Sign in without Google

`just dev` builds the backend with fake identity: you sign in as anyone you make up.
The "Continue with Google" button does not work locally, as it needs Google's credentials.

1. Open <http://localhost:5173>. You land on the sign-in page.
2. Open the browser's console (F12, then the Console tab).
3. Paste this, change the three values if you like, and press Enter:

   ```js
   await fetch('/api/fake-identity/sign-in', {
   	method: 'POST',
   	headers: { 'Content-Type': 'application/json' },
   	body: JSON.stringify({ subject: 'pat', email: 'pat@example.com', name: 'Pat Player' })
   });
   location.href = '/';
   ```

4. A new player lands on "What should we call you?", the field filled with `name` as Google would fill it.
   Press "Take my seat". From then on, `subject` signs you in as the same player.

- **Firefox** may ask you to type `allow pasting` in its console before it lets you paste.
- **The values:**
  - `subject` is the player's identity, as Google's account ID would be;
  - `email` is what `ADMIN_EMAILS` matches;
  - `name` only prefills the name step.
- **Signing in as an admin:** use an email from `ADMIN_EMAILS`. The name menu then holds "Admin".
- **Two players at once:** use a private window, or another browser, for the second one. Each holds its own session.
- **Signing out:** the name menu at the top right has "Sign out".

From a terminal, `curl` must send the dev origin, which every mutation needs:

```sh
curl --include --request POST --header 'Content-Type: application/json' --header 'Origin: http://localhost:5173' \
    --data '{"subject":"pat","email":"pat@example.com","name":"Pat Player"}' \
    http://localhost:8080/api/fake-identity/sign-in
```

The release image has no such route, and a build that has it refuses to start on Cloud Run.

## 3. Put the season in a phase

What the app shows depends on the current season's phase. `just import <file>` shows what an import would change;
`--apply` writes it. `curl -s http://localhost:8080/api/season` shows the phase.

| Phase | What home shows | How to get there |
|---|---|---|
| No season | The API's status | A fresh database (`just down`, then `just dev`) |
| Upcoming | "The nominees aren't in yet." | Import `seasons/99.toml`: below |
| Open | "Your ballot", and "Make your picks" in the navigation | Import the 98th's nominees as the 99th: below |
| Locked | "The ballot is sealed." | Move your browser's clock past the lock (section 4), or import with a lock in the past |
| Complete | The sealed view, until results arrive | Needs results, which the app cannot record yet (P8.1) |

### Upcoming: the real 99th, without nominees

```sh
just import seasons/99.toml --apply
```

### Open: last year's nominees, locking in 30 days

The 98th's nominees live in a test fixture. The import refuses a file not named for its ceremony,
so this writes them as `99.toml`, with a lock 30 days from now, in a temporary folder, as the end-to-end run does:

```sh
folder=$(mktemp -d)
sed -e 's/^ceremony = 98$/ceremony = 99/' \
    -e "s/^lock = .*/lock = $(date --utc --date='+30 days' +%Y-%m-%dT%H:%M:%SZ)/" \
    crates/adapters/tests/fixtures/98.toml > "$folder/99.toml"
just import "$folder/99.toml" --apply
rm -r "$folder"
```

Run it again whenever you want the lock 30 days out again; picks stay.

### Locked for everyone

The same commands with `--date='-1 day'` lock the season for every player.
To lock it for your browser alone, and to cross the lock while a page is open, use the clock of section 4.

### Back to Upcoming

```sh
just import seasons/99.toml --apply --force
```

Going back removes the 98th's nominees. Once anyone has picked, the import without `--force` writes nothing and says so,
listing the picks the removal deletes. `--force` deletes them.

## 4. Move the clock

A development build answers each request at the time its `fake_now` cookie names, an RFC 3339 instant
such as `2027-03-15T00:00:00Z`. Without the cookie it uses the real time.

- Each browser carries its own cookie, so moving one player's clock leaves the others alone.
- The release image has no such clock: the deployed app ignores the cookie.
- The cookie must be on path `/`, or `/api` never receives it.

In the console of a page of the app:

**A minute past the season's lock:**

```js
const { lock_at } = await (await fetch('/api/season')).json();
document.cookie = `fake_now=${new Date(Date.parse(lock_at) + 60_000).toISOString()}; path=/`;
location.reload();
```

**Any instant:**

```js
document.cookie = 'fake_now=2027-03-01T12:00:00Z; path=/';
location.reload();
```

**Back to the real time:**

```js
document.cookie = 'fake_now=; path=/; max-age=0';
location.reload();
```

The browser's dev tools show the cookie too: under Application → Cookies in Chrome, or Storage → Cookies in Firefox,
for `http://localhost:5173`. There you can edit its value or delete it.
The page reads the season when it loads or navigates, so reload after any change.

The clock moves everything that reads the server's time:
- the season's phase;
- the countdown to the lock;
- whether a pick is refused as locked;
- a session's age, which ends after 90 days without use.

## 5. A tour

Sign in first (section 2). At a phone's width the pages change their layout: in the dev tools, turn on the device
toolbar (Ctrl+Shift+M) and choose a width of 390.

### Upcoming

- Home is the notice:
  - the nominations date and the lock time, in your browser's zone;
  - the 24 categories, each "Awaiting nominees";
  - "How it works" beside them.
- The navigation has no game links. `/picks` sends you home.

### Open

**"Your ballot", empty.** A player without picks sees the invitation and "How it works".
"Make my first pick" opens the first category.

**"Make your picks", one category per URL,** such as `/picks/best-picture`:
- **Toggles.** Each nominee has a "Will win" and a "Should win" toggle, which save as you press them.
  - Pressing a second "Will win" releases the first.
  - Pressing a pressed toggle clears it.
  - The status at the bottom reads "All changes saved".
- **The category list** ticks each category with a will-win pick and counts "N of 24 picked".
  It folds away on a phone, under "All categories".
- **The Dark banner** counts down to the lock from the server's clock: move the clock (section 4) and it follows.
- **Moving around.**
  - Previous, Next and "Review my ballot" move between the categories and the review.
  - The whole ballot works from the keyboard: Tab to a toggle, Space or Enter to press it.
- **A failed save.** Run the two halves of `just dev` in two terminals (section 1). With a category open,
  stop `just dev-backend` (Ctrl+C) and press a toggle.
  - The press reverts, and the status reads "Couldn't save your pick." with "Try again".
  - Start the backend again, and "Try again" saves it.

**"Your ballot", with picks.** Home shows:
- "N predictions saved · M favorites";
- two tabs, "Your picks" and "Unpicked". The arrow keys, Home and End move between them;
- in each row, the prediction, the favorite or a dash, and Edit, which opens that category;
- "Finish my ballot", which opens the first category without a prediction. It disappears once all 24 have one.

### Locked: the sealed ballot

**From home.** Move the clock past the lock (section 4) and reload.
- Home is "The ballot is sealed.", with a "Picks locked" banner reading READ ONLY.
- It has two tabs, "Saved picks" and "No prediction". Each row shows the prediction, with the favorite under it.
- There is no Edit link and no toggle. `/picks` sends you home, and the navigation drops "Make your picks".

**Crossing the lock with a page open:**

1. With the clock at the real time, open a category, such as `/picks/directing`.
2. In the console, run the "a minute past the season's lock" snippet, without its last line, `location.reload();`.
3. Press a toggle.
4. The server refuses the save as locked. The page goes to the sealed ballot, with a notice:
   "Picks locked at …. Your last change came after the lock, so it wasn't saved."
   The notice takes the focus, so a screen reader reads it.
5. Run the "back to the real time" snippet to open the ballot again.

### Every phase

- **Settings** (name menu → Settings) changes the display name, and deletes the account after a confirmation.
- **Admin → Players** lists the players, newest first, for a player whose email is in `ADMIN_EMAILS`.
  Removing one deletes their picks and blocks their Google account. The blocked accounts are listed below,
  and that email can no longer sign in.
- **The privacy note** is at `/privacy`, linked from every page's footer.
- **A path that does not exist**, such as `/nope`, shows "This scene didn't make the final cut." inside the app.
- **The API down.** Stop `just dev-backend` and load any page: it reads "Something went wrong on our side."

## 6. See what the backend did

Grafana at <http://localhost:3000> needs no sign-in. Under Explore:
- **Traces:** choose the Tempo data source and query, for instance, every pick write:

  ```
  { resource.service.name = "gold-ballot" && span.http.route = "/api/ballot/{category}/{kind}" }
  ```

- **Logs:** choose Loki and query `{service_name="gold-ballot"}`.

A trace holds the request, the use case and each SQL statement. Telemetry carries route templates and player IDs,
never an email, a name or a pick.

## 7. Start over

- `just down`, then `just dev`: an empty database, with no season, player or pick.
- To sign every player out of one browser, delete the `localhost` cookies in its dev tools,
  or use Clear browsing data for the site.
