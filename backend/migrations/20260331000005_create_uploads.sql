CREATE TABLE uploads (
    id          UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    owner_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    item_id     UUID REFERENCES items(id) ON DELETE SET NULL,
    filename    TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size_bytes  BIGINT NOT NULL,
    storage_key TEXT NOT NULL,
    url         TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_uploads_owner ON uploads (owner_id);
CREATE INDEX idx_uploads_item ON uploads (item_id);
