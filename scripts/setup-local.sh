#!/usr/bin/env bash
set -euo pipefail

echo "==> Setting up local development environment"

# Copy env file if not present
if [ ! -f .env ]; then
    cp .env.example .env
    echo "    Created .env from .env.example"
fi

# Start infrastructure only (Postgres + Redis)
echo "==> Starting Postgres and Redis..."
docker compose up -d postgres redis

# Wait for services
echo "==> Waiting for services to be healthy..."
until docker compose exec -T postgres pg_isready -U app > /dev/null 2>&1; do
    sleep 1
done
echo "    Postgres ready"

until docker compose exec -T redis redis-cli ping > /dev/null 2>&1; do
    sleep 1
done
echo "    Redis ready"

# Install frontend deps
echo "==> Installing frontend dependencies..."
cd frontend && npm install && cd ..

echo ""
echo "==> Local setup complete!"
echo ""
echo "    Start backend:   cd backend  && cargo run"
echo "    Start frontend:  cd frontend && npm run dev"
echo ""
echo "    Or run everything in Docker: docker compose up"
