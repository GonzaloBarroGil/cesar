#!/bin/bash
set -euo pipefail

CONTAINER="cesar-postgres-1"
DB_USER="cesar"
DB_NAME="cesar"

usage() {
    echo "Usage: $0 <backup_file.sql.gz>"
    echo "Example: $0 ~/backups/cesar/cesar_backup_20260725_120000.sql.gz"
    exit 1
}

[ $# -eq 1 ] || usage

BACKUP_FILE="$1"

if [ ! -f "$BACKUP_FILE" ]; then
    echo "Error: file not found: $BACKUP_FILE"
    exit 1
fi

if ! docker ps --format '{{.Names}}' | grep -qx "$CONTAINER"; then
    echo "Error: container '$CONTAINER' is not running."
    echo "Start it with: cd ~/Repos/cesar && docker compose up -d postgres"
    exit 1
fi

echo "WARNING: This will overwrite the current '$DB_NAME' database."
echo "Backup file: $BACKUP_FILE ($(du -h "$BACKUP_FILE" | cut -f1))"
read -r -p "Are you sure? Type 'yes' to continue: " confirm
if [ "$confirm" != "yes" ]; then
    echo "Aborted."
    exit 1
fi

echo "Dropping existing connections..."
docker exec "$CONTAINER" psql -U "$DB_USER" -c "
    SELECT pg_terminate_backend(pg_stat_activity.pid)
    FROM pg_stat_activity
    WHERE pg_stat_activity.datname = '$DB_NAME'
      AND pid <> pg_backend_pid();
" > /dev/null 2>&1

echo "Dropping database..."
docker exec "$CONTAINER" dropdb -U "$DB_USER" --if-exists "$DB_NAME"

echo "Creating fresh database..."
docker exec "$CONTAINER" createdb -U "$DB_USER" "$DB_NAME"

echo "Restoring from $BACKUP_FILE..."
gunzip -c "$BACKUP_FILE" | docker exec -i "$CONTAINER" psql -U "$DB_USER" -d "$DB_NAME"

echo "Restore complete."
echo "Run migrations if needed: cd ~/Repos/cesar && sqlx migrate run"
