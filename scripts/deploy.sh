#!/usr/bin/env bash
set -euo pipefail

# ── Config ──────────────────────────────────────────────────────
REGISTRY="${REGISTRY:-ghcr.io}"
REPO="${REPO:-your-org/upgrade}"
TAG="${TAG:-$(git rev-parse --short HEAD)}"
NAMESPACE="upgrade"

echo "==> Building images (tag: $TAG)"

# ── Build & Push ────────────────────────────────────────────────
docker build -t "$REGISTRY/$REPO/backend:$TAG"  -t "$REGISTRY/$REPO/backend:latest"  ./backend
docker build -t "$REGISTRY/$REPO/frontend:$TAG" -t "$REGISTRY/$REPO/frontend:latest" ./frontend

docker push "$REGISTRY/$REPO/backend:$TAG"
docker push "$REGISTRY/$REPO/backend:latest"
docker push "$REGISTRY/$REPO/frontend:$TAG"
docker push "$REGISTRY/$REPO/frontend:latest"

echo "==> Deploying to Kubernetes (namespace: $NAMESPACE)"

# ── Apply K8s manifests ─────────────────────────────────────────
kubectl apply -f k8s/namespace.yaml

# Secrets (must exist before deployments)
kubectl apply -f k8s/secrets/

# Infrastructure
kubectl apply -f k8s/postgres/
kubectl apply -f k8s/redis/

# Wait for infra readiness
kubectl -n "$NAMESPACE" rollout status deployment/postgres --timeout=120s
kubectl -n "$NAMESPACE" rollout status deployment/redis   --timeout=120s

# Application — update image tags
kubectl -n "$NAMESPACE" set image deployment/backend  backend="$REGISTRY/$REPO/backend:$TAG"
kubectl -n "$NAMESPACE" set image deployment/frontend frontend="$REGISTRY/$REPO/frontend:$TAG"

kubectl apply -f k8s/backend/
kubectl apply -f k8s/frontend/

# Wait for app readiness
kubectl -n "$NAMESPACE" rollout status deployment/backend  --timeout=180s
kubectl -n "$NAMESPACE" rollout status deployment/frontend --timeout=180s

echo "==> Deployment complete"
kubectl -n "$NAMESPACE" get pods
