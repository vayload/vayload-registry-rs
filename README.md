# Vayload Registry (Rust)

> **Note:** This project has been migrated to Go. The new implementation is available at [vayload-registry](https://github.com/vayload/vayload-registry).

Rust backend for Vayload's plugin registry system, built with Actix Web and DDD + Clean Architecture.

## Features

- **Authentication**: JWT, OAuth (GitHub, Google), Scrypt hashing
- **Plugin Management**: CRUD, versioning, dependencies, downloads
- **Token System**: API tokens for programmatic access
- **Storage**: Local disk, Cloudflare R2
- **Databases**: SQLite, Turso (libsql), PostgreSQL
- **Rate Limiting**: Abuse protection
- **DDD Architecture**: Rich domain with services and use cases

## Tech Stack

- **Runtime**: Rust 2021
- **Web Framework**: Actix Web 4
- **ORM**: SQLx
- **Auth**: JWT, Scrypt, OAuth2
- **Logging**: Tracing
- **Database**: SQLite/Turso, PostgreSQL

## Project Structure

```
src/
├── domain/           # Domain entities and business rules
├── services/         # Use cases and orchestration
├── infrastructure/   # Concrete implementations
│   ├── databases/    # Repositories (SQLite, PostgreSQL, Turso)
│   ├── security/    # JWT, hashing, OAuth
│   └── storage/     # Storage (local, R2)
├── transports/      # HTTP controllers and DTOs
├── config/          # Application configuration
├── errors/          # Error handling
└── container/       # Dependency injection
```

## Configuration

Copy `config.example.toml` to `config.toml` and configure:

```toml
[app]
debug = false

[server]
host = "localhost"
port = 8080

[database]
driver = "sqlite"
url = "sqlite:./data/vayload_registry.db"

[oauth.github_web]
client_id = "xxx"
client_secret = "xxx"
```

## Building

```bash
# Development
cargo run

# Production (with features)
cargo build --release --features "turso,storage-local"
```

### Available Features

| Feature         | Description            |
| --------------- | ---------------------- |
| `sqlite`        | SQLite support         |
| `turso`         | Turso (libsql) support |
| `postgres`      | PostgreSQL support     |
| `storage-local` | Local storage          |
| `r2`            | Cloudflare R2 storage  |

## API Endpoints

### Authentication

- `POST /auth/register` - User registration
- `POST /auth/login` - Login
- `GET /auth/me` - Current user
- `POST /auth/me/logout` - Logout

### Plugins (Public)

- `GET /plugins` - List plugins
- `GET /plugins/:id` - Get plugin
- `GET /plugins/:id/:version` - Get specific version

### Plugins (Authenticated)

- `POST /plugins` - Create plugin
- `PATCH /plugins/:id` - Update plugin
- `POST /plugins/:id/upload` - Upload new version

### Utilities

- `GET /ping` - Health check

## Migration to Go

This project was migrated to Go to simplify deployment and maintenance. The new implementation uses:

- **Framework**: Fiber (gofiber/fiber)
- **ORM**: sqlx
- **Configuration**: TOML
- **Logging**: Zerolog

## License

MIT License - see [LICENSE.md](./LICENSE.md)
