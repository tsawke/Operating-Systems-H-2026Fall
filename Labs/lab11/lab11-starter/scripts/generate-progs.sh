#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../lab11-pagefault"
export LC_ALL=C

output=src/progs/progs.rs
tmp="$(mktemp "${output}.XXXXXX")"
trap 'rm -f "$tmp"' EXIT

sources=(user/*.c)
if [[ ! -e "${sources[0]}" ]]; then
    echo "user/ 中没有 C 源文件。" >&2
    exit 1
fi

for source in "${sources[@]}"; do
    name="$(basename "$source" .c)"
    symbol="$(printf '%s' "$name" | tr '[:lower:]-' '[:upper:]_')"
    if [[ ! "$symbol" =~ ^[A-Z_][A-Z0-9_]*$ ]]; then
        echo "不支持的用户程序名：$name" >&2
        exit 1
    fi
    printf 'const %s: &[u8] =\n' "$symbol" >>"$tmp"
    printf '    include_bytes_aligned::include_bytes_aligned!(32, "../../target/user_prog/%s");\n' "$name" >>"$tmp"
done

cat >>"$tmp" <<'EOF'

pub fn init() {
    super::USER_PROGS.call_once(|| {
        let mut user_progs = alloc::collections::btree_map::BTreeMap::new();
EOF

for source in "${sources[@]}"; do
    name="$(basename "$source" .c)"
    symbol="$(printf '%s' "$name" | tr '[:lower:]-' '[:upper:]_')"
    printf '        user_progs.insert("%s", %s);\n' "$name" "$symbol" >>"$tmp"
done

cat >>"$tmp" <<'EOF'
        user_progs
    });
}
EOF

chmod 644 "$tmp"
mv "$tmp" "$output"
trap - EXIT
echo "已生成 $output"
