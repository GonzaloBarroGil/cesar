#!/bin/sh
set -e

echo "=== Running seed_admin ==="
export ADMIN_USERNAME="${ADMIN_USERNAME:-admin}"
if [ -z "$ADMIN_PASSWORD" ]; then
    echo "ADMIN_PASSWORD not set, skipping admin user creation"
else
    ./seed_admin
fi
echo "=== Starting cesar server ==="
exec ./cesar
