CREATE DOMAIN ulid AS varchar(26)
	CHECK (
    	LENGTH(VALUE) = 26
    	AND VALUE ~ '^[0123456789abcdefghjkmnpqrstvwxyz]{26}$'
	);


-- Tabla de usuarios
CREATE TABLE IF NOT EXISTS users (
    id              ulid          PRIMARY KEY,
    username        varchar(60)   NOT NULL UNIQUE,
    email           varchar(255)  UNIQUE,
    password_hash   varchar(255),
    avatar_url      text,
    provider        varchar(20)   NOT NULL 
        CHECK (provider IN ('local', 'github', 'google', 'gitlab', 'other')),
    provider_id     varchar(100),
    is_active       boolean       NOT NULL DEFAULT true,
    role            varchar(20)   NOT NULL DEFAULT 'developer'
        CHECK (role IN ('admin', 'moderator', 'developer', 'viewer')),
    verified_at     timestamptz,
    created_at      timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,
    last_login_at   timestamptz
);

CREATE INDEX idx_users_email          ON users (email);
CREATE INDEX idx_users_provider_pair  ON users (provider, provider_id);


-- Plugins
CREATE TABLE IF NOT EXISTS plugins (
    id                ulid          PRIMARY KEY,
    owner_id          ulid          NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name              varchar(200)  NOT NULL,
    slug              varchar(120)  NOT NULL UNIQUE,
    description       text,
    homepage_url      text,
    repo_url          text,
    documentation_url text,
    readme            text,
    license           varchar(100),
    visibility        varchar(20)   NOT NULL 
        CHECK (visibility IN ('public', 'private', 'unlisted')),
    categories        jsonb,                    -- ['cat1', 'cat2']
    tags              jsonb,                    -- ['tag1', 'tag2']
    status            varchar(20)   NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'published', 'deprecated', 'archived', 'yanked')),
    pricing_type      varchar(20)   NOT NULL DEFAULT 'free'
        CHECK (pricing_type IN ('free', 'paid', 'subscription', 'donation')),
    total_downloads   bigint        NOT NULL DEFAULT 0,
    created_at        timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_plugins_owner_id     ON plugins (owner_id);
CREATE INDEX idx_plugins_slug         ON plugins (slug);
CREATE INDEX idx_plugins_status       ON plugins (status);


-- Versiones de plugins
CREATE TABLE IF NOT EXISTS plugin_versions (
    id                ulid          PRIMARY KEY,
    plugin_id         ulid          NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    version           varchar(50)   NOT NULL,          -- semver o similar
    published_at      timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,
    yanked            boolean       NOT NULL DEFAULT false,
    yank_reason       text,
    manifest_json     jsonb         NOT NULL,
    sha256            varchar(64)   NOT NULL,
    filename          varchar(255)  NOT NULL,
    size_bytes        bigint        NOT NULL,
    downloads_count   bigint        NOT NULL DEFAULT 0,
    min_app_version   varchar(50),
    max_app_version   varchar(50),
    changelog         text,
    created_at        timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,

    UNIQUE (plugin_id, version)
);

CREATE INDEX idx_plugin_versions_plugin  ON plugin_versions (plugin_id);
CREATE INDEX idx_plugin_versions_yanked  ON plugin_versions (plugin_id, yanked);


-- API Keys
CREATE TABLE IF NOT EXISTS api_keys (
    id              ulid          PRIMARY KEY,
    user_id         ulid          NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key_hash        varchar(255)  NOT NULL UNIQUE,
    key_prefix      varchar(12)   NOT NULL,          -- primeros 8-12 chars para búsqueda rápida
    name            varchar(100)  NOT NULL,
    scope           varchar(100)  NOT NULL,          -- 'global', 'plugin:slug', 'read:plugin:slug'
    created_at      timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP,
    last_used_at    timestamptz,
    expires_at      timestamptz,
    revoked_at      timestamptz,
    revoked_reason  text
);

CREATE INDEX idx_api_keys_user          ON api_keys (user_id);
CREATE INDEX idx_api_keys_prefix        ON api_keys (key_prefix);
CREATE INDEX idx_api_keys_hash          ON api_keys (key_hash);
CREATE INDEX idx_api_keys_active        ON api_keys (user_id) 
    WHERE revoked_at IS NULL;               -- partial index → muy útil


-- Dependencias entre versiones
CREATE TABLE IF NOT EXISTS plugin_dependencies (
    id                    ulid        PRIMARY KEY,
    plugin_version_id     ulid        NOT NULL REFERENCES plugin_versions(id) ON DELETE CASCADE,
    dependency_name       varchar(120) NOT NULL,
    version_requirement   varchar(100) NOT NULL,     -- '^1.0.0', '>=2.0 <3.0'
    is_optional           boolean     NOT NULL DEFAULT false,
    created_at            timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_plugin_deps_version ON plugin_dependencies (plugin_version_id);


-- Estadísticas diarias (para gráficos, rankings)
CREATE TABLE IF NOT EXISTS plugin_stats (
    id          ulid        PRIMARY KEY,
    plugin_id   ulid        NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    date        date        NOT NULL,
    downloads   bigint      NOT NULL DEFAULT 0,
    views       bigint      NOT NULL DEFAULT 0,
    created_at  timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP,

    UNIQUE (plugin_id, date)
);

CREATE INDEX idx_plugin_stats_plugin_date ON plugin_stats (plugin_id, date DESC);


-- Reviews / calificaciones
CREATE TABLE IF NOT EXISTS plugin_reviews (
    id          ulid        PRIMARY KEY,
    plugin_id   ulid        NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    user_id     ulid        NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    rating      smallint    NOT NULL CHECK (rating BETWEEN 1 AND 5),
    title       varchar(200),
    comment     text,
    version     varchar(50),               -- versión que probó el usuario
    created_at  timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at  timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP,

    UNIQUE (plugin_id, user_id)
);

CREATE INDEX idx_reviews_plugin ON plugin_reviews (plugin_id);
CREATE INDEX idx_reviews_user   ON plugin_reviews (user_id);
CREATE INDEX idx_reviews_rating ON plugin_reviews (rating);


-- Colaboradores
CREATE TABLE IF NOT EXISTS plugin_collaborators (
    id          ulid        PRIMARY KEY,
    plugin_id   ulid        NOT NULL REFERENCES plugins(id) ON DELETE CASCADE,
    user_id     ulid        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role        varchar(20) NOT NULL DEFAULT 'contributor'
        CHECK (role IN ('owner', 'maintainer', 'contributor', 'tester', 'viewer')),
    added_at    timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP,
    added_by    ulid        NOT NULL REFERENCES users(id),

    UNIQUE (plugin_id, user_id)
);

CREATE INDEX idx_collaborators_plugin ON plugin_collaborators (plugin_id);
CREATE INDEX idx_collaborators_user   ON plugin_collaborators (user_id);


-- Registro de auditoría
CREATE TABLE IF NOT EXISTS audit_logs (
    id              ulid          PRIMARY KEY,
    user_id         ulid          REFERENCES users(id) ON DELETE SET NULL,
    action          varchar(80)   NOT NULL,          -- 'plugin.created', 'version.published', 'api_key.revoked'
    resource_type   varchar(50)   NOT NULL,          -- 'plugin', 'version', 'user', 'api_key'
    resource_id     ulid          NOT NULL,
    metadata        jsonb,
    ip_address      inet,
    user_agent      text,
    created_at      timestamptz   NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_audit_user_time     ON audit_logs (user_id, created_at DESC);
CREATE INDEX idx_audit_resource      ON audit_logs (resource_type, resource_id);
CREATE INDEX idx_audit_created       ON audit_logs (created_at DESC);