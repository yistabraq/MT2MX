#!/usr/bin/env bash
# Usage : ./run_matrix.sh [http://localhost:3000]   (nécessite jq et mt103.json)
BASE=${1:-http://localhost:3000}
jq -r 'to_entries[] | [.key, .value.route, .value.expected_status, .value.token] | @tsv' tokens.json |
while IFS=$'\t' read -r name route exp tok; do
  got=$(curl -s -o /dev/null -w "%{http_code}" -X POST "$BASE$route" \
        -H "Authorization: Bearer $tok" -H "Content-Type: application/json" -d @mt103.json)
  [ "$got" = "$exp" ] && r=OK || r=ECHEC
  printf "%-28s attendu=%s obtenu=%s  %s\n" "$name" "$exp" "$got" "$r"
done
