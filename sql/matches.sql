DO $setup$
BEGIN
  IF to_regnamespace('dg_match') IS NULL THEN
    CREATE SCHEMA dg_match;
  END IF;
END
$setup$;
CREATE TABLE IF NOT EXISTS dg_match.match_sessions (
    id uuid PRIMARY KEY,
    game_id text NOT NULL,
    release_id text NOT NULL REFERENCES dg_match.releases(id),
    client_entry text NOT NULL,
    game_protocol integer NOT NULL,
    checkpoint_schema integer,
    recovery text NOT NULL CHECK (recovery IN ('abort','checkpoint')),
    seats integer NOT NULL CHECK (seats BETWEEN 1 AND 32),
    requested_map text,
    map_id text,
    config jsonb NOT NULL,
    seed bigint NOT NULL,
    phase text NOT NULL DEFAULT 'reserved' CHECK (phase IN ('reserved','running','finished','aborted')),
    owner uuid,
    lease_until timestamptz,
    tick bigint NOT NULL DEFAULT 0,
    clock_us bigint NOT NULL DEFAULT 0,
    acknowledged bigint[] NOT NULL,
    checkpoint bytea,
    terminal jsonb,
    final_views jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz
);
CREATE INDEX IF NOT EXISTS match_sessions_running ON dg_match.match_sessions(lease_until) WHERE phase='running';
CREATE TABLE IF NOT EXISTS dg_match.match_leaves (
    match_id uuid NOT NULL REFERENCES dg_match.match_sessions(id),
    seat integer NOT NULL,
    PRIMARY KEY(match_id,seat)
);
CREATE TABLE IF NOT EXISTS dg_match.match_result_outbox (
    match_id uuid PRIMARY KEY REFERENCES dg_match.match_sessions(id),
    payload jsonb NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    next_try timestamptz NOT NULL DEFAULT now(),
    delivered_at timestamptz
);
CREATE INDEX IF NOT EXISTS match_result_due ON dg_match.match_result_outbox(next_try) WHERE delivered_at IS NULL;


ALTER TABLE dg_match.match_sessions ADD COLUMN IF NOT EXISTS ranked boolean NOT NULL DEFAULT false;
CREATE TABLE IF NOT EXISTS dg_match.platform_result_outbox (
    match_id uuid PRIMARY KEY REFERENCES dg_match.match_sessions(id),
    payload jsonb NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    next_try timestamptz NOT NULL DEFAULT now(),
    delivered_at timestamptz
);
CREATE INDEX IF NOT EXISTS match_platform_result_due ON dg_match.platform_result_outbox(next_try) WHERE delivered_at IS NULL;

-- Public rooms are short lived. The origin marker follows the match for its lifetime.
CREATE TABLE IF NOT EXISTS dg_match.lobbies (
 code text PRIMARY KEY, game text NOT NULL, seats integer NOT NULL CHECK(seats BETWEEN 1 AND 32),
 quick boolean NOT NULL, members text[] NOT NULL DEFAULT '{}', match_id uuid UNIQUE,
 successor text, created_at timestamptz NOT NULL DEFAULT now(),
 expires_at timestamptz NOT NULL DEFAULT now()+interval '10 minutes'
);
ALTER TABLE dg_match.lobbies ADD COLUMN IF NOT EXISTS first_seat integer CHECK(first_seat IN (0,1));
CREATE INDEX IF NOT EXISTS lobby_queue ON dg_match.lobbies(game,seats,created_at) WHERE quick AND match_id IS NULL;
CREATE INDEX IF NOT EXISTS lobby_expiry ON dg_match.lobbies(expires_at);
CREATE TABLE IF NOT EXISTS dg_match.lobby_matches(match_id uuid PRIMARY KEY);
