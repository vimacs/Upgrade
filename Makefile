.PHONY: dev dev-backend dev-frontend up down build logs clean

# Local development
dev-backend:
	cd backend && cargo watch -x run

dev-frontend:
	cd frontend && npm run dev

# Docker
up:
	docker compose up -d

down:
	docker compose down

build:
	docker compose build

logs:
	docker compose logs -f

clean:
	docker compose down -v --rmi local

# Database
db-migrate:
	cd backend && cargo run -- migrate

# Testing
test-backend:
	cd backend && cargo test

test-frontend:
	cd frontend && npm test
