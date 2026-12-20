-- Makes the table, if it is not there, as ../sql/tables.sql makes its own, and adds the columns
-- that later versions need to one that an earlier version made. Neither locks a table that is whole.
BEGIN;
SELECT pg_advisory_xact_lock(7340632);
DO $$
BEGIN
  IF to_regclass('installations') IS NULL THEN
    CREATE TABLE installations (
      desk text NOT NULL,
      id text NOT NULL,
      seen bigint NOT NULL,
      version text NOT NULL,
      webview text,
      os text,
      channel text,
      ring text,
      PRIMARY KEY (desk, id)
    );
  ELSIF NOT EXISTS (
    SELECT FROM information_schema.columns
    WHERE table_schema = current_schema() AND table_name = 'installations'
      AND column_name = 'ring'
  ) THEN
    ALTER TABLE installations ADD COLUMN channel text, ADD COLUMN ring text;
  END IF;
END
$$;
COMMIT;
