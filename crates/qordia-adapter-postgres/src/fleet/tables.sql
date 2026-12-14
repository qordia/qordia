-- Makes the table, if it is not there, as ../sql/tables.sql makes its own.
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
      PRIMARY KEY (desk, id)
    );
  END IF;
END
$$;
COMMIT;
