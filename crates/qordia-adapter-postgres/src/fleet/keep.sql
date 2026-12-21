INSERT INTO installations (desk, id, seen, version, webview, os, channel, ring)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
ON CONFLICT (desk, id) DO UPDATE
SET seen = EXCLUDED.seen, version = EXCLUDED.version, webview = EXCLUDED.webview, os = EXCLUDED.os,
  channel = EXCLUDED.channel, ring = EXCLUDED.ring
