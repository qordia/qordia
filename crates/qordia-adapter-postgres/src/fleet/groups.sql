SELECT version, webview, os, channel, ring, count(*), count(*) FILTER (WHERE seen >= $3)
FROM installations WHERE desk = $1 AND seen >= $2
GROUP BY version, webview, os, channel, ring ORDER BY version, webview, os, channel, ring
