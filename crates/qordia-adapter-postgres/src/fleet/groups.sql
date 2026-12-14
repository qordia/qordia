SELECT version, webview, os, count(*), count(*) FILTER (WHERE seen >= $3)
FROM installations WHERE desk = $1 AND seen >= $2
GROUP BY version, webview, os ORDER BY version, webview, os
