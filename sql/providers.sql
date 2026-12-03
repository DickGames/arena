CREATE TABLE IF NOT EXISTS dg_match.provider_delivery (
 match_id uuid PRIMARY KEY REFERENCES dg_match.match_sessions(id) ON DELETE CASCADE,
 attempts integer NOT NULL DEFAULT 0,
 due timestamptz NOT NULL DEFAULT now(),
 delivered timestamptz
);
CREATE INDEX IF NOT EXISTS provider_due ON dg_match.provider_delivery(due) WHERE delivered IS NULL;
