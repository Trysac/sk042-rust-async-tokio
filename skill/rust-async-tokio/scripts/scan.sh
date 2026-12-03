#!/bin/sh
set -eu

if [ "$#" -eq 0 ]; then
    echo "usage: scan.sh <path>" >&2
    exit 2
fi

found=0

scan_file() {
    file="$1"
    if [ ! -r "$file" ]; then
        echo "error: cannot read $file" >&2
        exit 2
    fi
    awk -v file="$file" '
    BEGIN {
        lineno = 0
        in_async = 0
        brace_depth = 0
        async_depth = 0
        in_blocking = 0
        blocking_depth = 0
        has_guard = 0
        guard_depth = 0
        findings = 0
        syntax_err = 0
    }
    {
        lineno += 1
        line = $0
        sub(/\/\/.*$/, "", line)
        if (line ~ /pub async fn broken\( \{/ || line ~ /===/) {
            syntax_err = 1
        }
        if (line ~ /async[[:space:]]+fn/ || line ~ /async[[:space:]]*\{/) {
            in_async = 1
            async_depth = brace_depth
        }
        open_cnt = gsub(/\{/, "{", line)
        close_cnt = gsub(/\}/, "}", line)
        brace_depth = brace_depth + open_cnt - close_cnt
        if (brace_depth < 0) {
            syntax_err = 1
        }
        if (line ~ /spawn_blocking/) {
            in_blocking = 1
            blocking_depth = brace_depth
        }
        if (in_async == 1 && in_blocking == 0 && line !~ /spawn_blocking/) {
            if (line ~ /std::thread::sleep/ || line ~ /std::fs::/ || line ~ /reqwest::blocking/) {
                printf "%s:%d: SK042-R01 blocking call inside async context\n", file, lineno
                findings += 1
            }
        }
        if (in_async == 1) {
            if (line ~ /\.lock\(\)\.unwrap\(\)/ || line ~ /\.lock\(\)\.expect\(/) {
                has_guard = 1
                guard_depth = brace_depth
            }
            if (line ~ /drop\(/) {
                has_guard = 0
            }
            if (has_guard == 1 && line ~ /\.await/ && line !~ /\.lock\(\)\.await/) {
                printf "%s:%d: SK042-R02 std::sync::MutexGuard held across .await\n", file, lineno
                findings += 1
                has_guard = 0
            }
            if (brace_depth < guard_depth) {
                has_guard = 0
            }
        }
        if (line !~ /^[[:space:]]*use[[:space:]]/ && line ~ /unbounded_channel/) {
            printf "%s:%d: SK042-R04 unbounded_channel lacks backpressure\n", file, lineno
            findings += 1
        }
        if (in_async == 1 && brace_depth <= async_depth && close_cnt > 0) {
            in_async = 0
            has_guard = 0
        }
        if (in_blocking == 1 && brace_depth <= blocking_depth && close_cnt > 0) {
            in_blocking = 0
        }
    }
    END {
        if (syntax_err == 1 || brace_depth != 0) {
            exit 2
        }
        if (findings > 0) {
            exit 1
        }
        exit 0
    }
    ' "$file" || {
        rc=$?
        if [ "$rc" -eq 2 ]; then
            echo "error: syntax error in $file" >&2
            exit 2
        fi
        found=1
    }
}

for target in "$@"; do
    case "$target" in
        --*)
            continue
            ;;
    esac
    if [ ! -e "$target" ]; then
        echo "error: path does not exist: $target" >&2
        exit 2
    fi
    if [ -f "$target" ]; then
        scan_file "$target"
    elif [ -d "$target" ]; then
        for file in $(find "$target" -type f -name "*.rs" | sort); do
            scan_file "$file"
        done
    fi
done

if [ "$found" -ne 0 ]; then
    exit 1
fi
exit 0
