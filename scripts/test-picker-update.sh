#!/bin/sh
# Run after cargo build. Use a private bus so the user's picker is never touched.
set -eu
exec dbus-run-session -- sh -seu -- "${1:-target/debug/veyra}" <<'TEST'
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cp "$1" "$dir/veyra"
"$dir/veyra" --portal &
pid=$!
trap 'kill "$pid" 2>/dev/null || :; rm -rf "$dir"' EXIT
name=org.freedesktop.impl.portal.desktop.veyra
gdbus wait --session --timeout 5 "$name"

for method in OpenFile SaveFile SaveFiles; do
    cat > "$dir/new" <<EOF
#!/bin/sh
test "\$1" = --picker-json || exit 1
cat >/dev/null
echo '{"uris":["file:///$method"],"choices":[]}'
EOF
    chmod +x "$dir/new"
    mv "$dir/new" "$dir/veyra"
    gdbus call --session --dest "$name" --object-path /org/freedesktop/portal/desktop \
        --method "org.freedesktop.impl.portal.FileChooser.$method" \
        /request/test test '' title '{}' | grep -F "file:///$method"
done
TEST
