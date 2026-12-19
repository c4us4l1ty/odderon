#!/bin/sh
# Every gate, unpiped, in the order that fails fastest.
#
# The reason this exists is a habit, not a tool: `node tools/preflight-rust.mjs f | grep -v SCOPE`
# reports success when the only output is a failure line, because `$?` after a pipeline is the last
# command's. That masked five failing checks in one session. Nothing here goes through a pipe that
# can hide an exit code.
#
# Usage: tools/preflight-all.sh [file ...]   (default: every tracked .rs file)
set -u
status=0

files="$*"
if [ -z "${files}" ]; then
    files=$(git ls-files '*.rs')
fi

for f in ${files}; do
    out=$(node tools/preflight-rust.mjs "${f}" 2>&1)
    case "${out}" in
        *FAIL*|*RUSTFMT*|*"over 100 cols"*)
            printf '%s\n' "${out}"
            status=1
            ;;
    esac
done

node tools/check-width.mjs || status=1
node tools/check-row-count.mjs || status=1
bash ci/kernel-policy.sh || status=1

# The five traps from #383, each of which has cost a CI cycle more than once. These are heuristics
# on purpose: a hit is a question, a miss proves nothing, and neither is a substitute for the gates
# above.
for f in ${files}; do
    awk -v file="${f}" '
        length($0) > 100 && $0 !~ /^[[:space:]]*(\/\/|\/\*|\*)/ && $0 !~ /^#\[allow\(/ { printf "%s:%d: over 100 columns (%d)\n", file, NR, length($0) }
        /MonkhorstPack::new\([^)]*[a-z]\)/ && $0 ~ /u8/ { printf "%s:%d: MonkhorstPack::new takes usize\n", file, NR }
        /&[a-zA-Z_.]*\.primitive\(/ { printf "%s:%d: primitive() already borrows\n", file, NR }
        /for [a-z_]+ in 0\.\.[0-9]/ { printf "%s:%d: range loop over a fixed array is needless_range_loop\n", file, NR }
        /\.abs\(\)|\.max\(/ { printf "%s:%d: fabs/fmax, not .abs/.max, in helicity-laws\n", file, NR }
    ' "${f}"
done | sed 's/^/TRAP /' > /tmp/preflight-traps.txt

# A trap hit is a question, not a verdict: `#[allow(...)]` lines and long messages past the 100-column
# rule are legal, and the gates above are the ones that decide. So these warn and exit 0 unless
# PREFLIGHT_TRAPS=strict, which is what a workflow would set once the tree is clean of them.
if [ -s /tmp/preflight-traps.txt ]; then
    cat /tmp/preflight-traps.txt
    if [ "${PREFLIGHT_TRAPS:-warn}" = "strict" ]; then
        status=1
    fi
fi

[ "${status}" -eq 0 ] && echo "ok  all gates"
exit "${status}"
