#!/bin/bash
set -euo pipefail

BACKUP_DIR="$HOME/backups/cesar"
CONTAINER="cesar-postgres-1"
DB_USER="cesar"
DB_NAME="cesar"
RETENTION=7

TIMESTAMP=$(date +%Y%m%d_%H%M%S)
FILE="$BACKUP_DIR/cesar_backup_${TIMESTAMP}.sql.gz"

mkdir -p "$BACKUP_DIR"

if ! docker ps --format '{{.Names}}' | grep -qx "$CONTAINER"; then
    echo "Error: container '$CONTAINER' is not running."
    echo "Start it with: cd ~/Repos/cesar && docker compose up -d postgres"
    exit 1
fi

echo "Backing up $DB_NAME from $CONTAINER..."
docker exec "$CONTAINER" pg_dump -U "$DB_USER" "$DB_NAME" | gzip > "$FILE"

echo "Backup saved: $FILE ($(du -h "$FILE" | cut -f1))"

echo "Rotating old backups (keeping last $RETENTION)..."
ls -1t "$BACKUP_DIR"/cesar_backup_*.sql.gz 2>/dev/null | tail -n +$((RETENTION + 1)) | while read -r old; do
    rm -f "$old"
    echo "  removed: $(basename "$old")"
done

echo "Done."
