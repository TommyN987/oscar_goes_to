-- The game: seasons with their films, categories and nominees; each player's picks; the results log.
-- Postgres keeps every pick to rules 1.2.1 and 1.2.2 itself (spec rule 4.1.10). No column holds a score or a phase:
-- both are derived on every read (spec rules 1.4.2 and 1.1.5).

CREATE TABLE seasons (
    ceremony INTEGER CONSTRAINT seasons_pkey PRIMARY KEY
        CONSTRAINT seasons_ceremony_is_positive CHECK (ceremony > 0),
    -- Picks may be set, changed and cleared until this instant (spec rule 1.2.5).
    lock_at TIMESTAMPTZ NOT NULL,
    -- Shown on the Upcoming notice when the season file gives it (spec rule 4.1.11).
    nominations_on DATE
);

-- A key is the season file's own name for a film, category or nominee; re-import matches by it (spec rule 4.1.2).
CREATE TABLE films (
    id BIGINT GENERATED ALWAYS AS IDENTITY CONSTRAINT films_pkey PRIMARY KEY,
    ceremony INTEGER NOT NULL CONSTRAINT films_ceremony_fkey REFERENCES seasons (ceremony),
    key TEXT NOT NULL CONSTRAINT films_key_format CHECK (key ~ '^[a-z0-9-]+$'),
    title TEXT NOT NULL,
    CONSTRAINT films_key_unique UNIQUE (ceremony, key)
);

CREATE TABLE categories (
    id BIGINT GENERATED ALWAYS AS IDENTITY CONSTRAINT categories_pkey PRIMARY KEY,
    ceremony INTEGER NOT NULL CONSTRAINT categories_ceremony_fkey REFERENCES seasons (ceremony),
    key TEXT NOT NULL CONSTRAINT categories_key_format CHECK (key ~ '^[a-z0-9-]+$'),
    name TEXT NOT NULL,
    position INTEGER NOT NULL,
    -- What a nominee's headline names when it has no title of its own (spec rule 4.1.12).
    leads_with TEXT NOT NULL CONSTRAINT categories_leads_with_is_known CHECK (leads_with IN ('film', 'credit')),
    CONSTRAINT categories_key_unique UNIQUE (ceremony, key),
    -- Checked at commit, so an import can reorder the categories in one transaction.
    CONSTRAINT categories_position_unique UNIQUE (ceremony, position) DEFERRABLE INITIALLY DEFERRED
);

-- One entry in one category; the same person may be nominated twice in a category (spec rule 1.1.3).
CREATE TABLE nominees (
    id BIGINT GENERATED ALWAYS AS IDENTITY CONSTRAINT nominees_pkey PRIMARY KEY,
    -- A forced import that removes a category removes its nominees, and their picks and winners with them (spec rule 4.1.6).
    category_id BIGINT NOT NULL CONSTRAINT nominees_category_id_fkey REFERENCES categories (id) ON DELETE CASCADE,
    key TEXT NOT NULL CONSTRAINT nominees_key_format CHECK (key ~ '^[a-z0-9-]+$'),
    position INTEGER NOT NULL,
    film_id BIGINT NOT NULL CONSTRAINT nominees_film_id_fkey REFERENCES films (id),
    credit TEXT,
    -- The nominee's own title, such as a song's (spec rule 4.1.12).
    title TEXT,
    CONSTRAINT nominees_key_unique UNIQUE (category_id, key),
    CONSTRAINT nominees_position_unique UNIQUE (category_id, position) DEFERRABLE INITIALLY DEFERRED,
    -- What a pick and a winner reference, so each names a nominee of its own category (spec rule 1.2.2).
    CONSTRAINT nominees_id_in_category_unique UNIQUE (category_id, id)
);

-- A player's pick: one row per kind and category, deleted when the pick is cleared.
CREATE TABLE picks (
    -- Deleting or removing a player deletes their picks (spec rules 1.6.6 and 1.6.7).
    player_id BIGINT NOT NULL CONSTRAINT picks_player_id_fkey REFERENCES players (id) ON DELETE CASCADE,
    category_id BIGINT NOT NULL,
    kind TEXT NOT NULL CONSTRAINT picks_kind_is_known CHECK (kind IN ('will_win', 'should_win')),
    nominee_id BIGINT NOT NULL,
    -- At most one pick of each kind per category (spec rule 1.2.1).
    CONSTRAINT picks_pkey PRIMARY KEY (player_id, category_id, kind),
    -- The nominee is one of the pick's own category (spec rule 1.2.2).
    CONSTRAINT picks_nominee_in_category_fkey FOREIGN KEY (category_id, nominee_id)
        REFERENCES nominees (category_id, id) ON DELETE CASCADE
);

-- Finds a nominee's picks: to count them before an import removes it, and to delete them with it.
CREATE INDEX picks_nominee ON picks (category_id, nominee_id);

-- The results log: each entry records a category's whole result, its winners or none when cleared.
-- A category's result is its latest entry, the one with the highest ID: IDs follow the order entries are written in,
-- where two entries may share an instant. A correction adds an entry (spec rule 1.3.5).
-- A forced import that removes a winning nominee removes its wins from every entry, so an entry it was the only
-- winner of then reads as cleared (spec rule 4.1.6).
CREATE TABLE result_entries (
    id BIGINT GENERATED ALWAYS AS IDENTITY CONSTRAINT result_entries_pkey PRIMARY KEY,
    category_id BIGINT NOT NULL CONSTRAINT result_entries_category_id_fkey REFERENCES categories (id) ON DELETE CASCADE,
    recorded_at TIMESTAMPTZ NOT NULL,
    -- The admin who recorded it; NULL once that player is deleted, and the entry stays (spec rule 3.5.2).
    recorded_by BIGINT CONSTRAINT result_entries_recorded_by_fkey REFERENCES players (id) ON DELETE SET NULL,
    -- What a winner references, so it is filed under its entry's category.
    CONSTRAINT result_entries_id_in_category_unique UNIQUE (id, category_id)
);

-- Finds a category's latest entry.
CREATE INDEX result_entries_category_latest ON result_entries (category_id, id);

-- One winning nominee of an entry; a category may have more than one winner (spec rule 1.3.2).
CREATE TABLE result_entry_winners (
    entry_id BIGINT NOT NULL,
    category_id BIGINT NOT NULL,
    nominee_id BIGINT NOT NULL,
    CONSTRAINT result_entry_winners_pkey PRIMARY KEY (entry_id, nominee_id),
    CONSTRAINT result_entry_winners_entry_category_fkey FOREIGN KEY (entry_id, category_id)
        REFERENCES result_entries (id, category_id) ON DELETE CASCADE,
    -- The winner is a nominee of the entry's category, as a pick's is (spec rule 1.2.2).
    CONSTRAINT result_entry_winners_nominee_in_category_fkey FOREIGN KEY (category_id, nominee_id)
        REFERENCES nominees (category_id, id) ON DELETE CASCADE
);

-- Finds a nominee's wins: to count them before an import removes it, and to delete them with it.
CREATE INDEX result_entry_winners_nominee ON result_entry_winners (category_id, nominee_id);
