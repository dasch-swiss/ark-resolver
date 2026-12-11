---
dune_map: true
schema_version: 2
date: 2026-11-11
---

# ARCH-MAP.md

## Overview

The ARK resolver turns DaSCH ARK identifiers (`ark:/72163/...`) into redirects to the pages they identify, and converts between ARKs and DSP resource IRIs. It is a Python Sanic service with a Rust extension (`ark_resolver._rust`, built by Bazel's `pyo3_extension` rule from the same crate). The Rust side is a reimplementation in progress: every ARK request runs Python and Rust side by side, **the Python result is served**, and the Rust result is only compared and reported (shadow execution). Redirect targets come from an INI registry held in `dasch-swiss/ark-resolver-data`. Rust layering follows `docs/adr/0001-adopt-hexagonal-architecture.md`. Domain vocabulary is in `CONTEXT.md`.

## Components

### http-service

- **Paths:** `ark_resolver/ark.py`, `ark_resolver/routes/**`, `ark_resolver/error_diagnostics.py`, `ark_resolver/tracing.py`, `ark_resolver/__init__.py`, `tests/test_cors_headers.py`, `tests/test_error_diagnostics.py`, `tests/test_redirect_head.py`
- **Purpose:** The Sanic app. It serves the routes, owns settings loading and reloading, and wires in Sentry and OpenTelemetry.
- **Key entities:** `app`, `main`, `server`, `load_settings`, `reload_config`, `schedule_reload`, `get_safe_config`, `add_cors_headers`, `init_tracing_and_sentry`, `redirect_bp`, `convert_bp`, `health_bp`, `pre_validate_ark`, `classify_exception`, `report_error_to_sentry`, `error_response`, `ArkErrorCode`, `tracer`
- **Public interface:**
  - HTTP:
    - `GET|HEAD /<ark>`: redirect.
    - `GET /convert/<ark>`: ARK to IRI.
    - `GET /health/`.
    - `GET|HEAD /config`: config with the secret stripped.
    - `POST /reload`: GitHub webhook, HMAC-SHA1 via `X-Hub-Signature`.
  - CLI: `bazel run //:ark_resolver_bin -- -s | -i | -a` (in the image, the `oci_image` entrypoint runs the same binary).
  - Tests use `load_settings()` directly.
- **Local-context kit:** `ark_resolver/ark.py`, `ark_resolver/routes/redirect.py`, `ark_resolver/routes/convert.py`, `ark_resolver/error_diagnostics.py`, `ark_resolver/parallel_execution.py`, `ark_resolver/ark_url_rust.py`, `tests/test_redirect_head.py`
- **Depends on:** shadow-bridge, python-resolution, rust-adapters (direct `_rust` import in `ark.py` for `load_settings`, `initialize_debug_tracing`, `log_environment_variables`)
- **Used by:** build-and-delivery (`oci_image` entrypoint, the `/app/healthcheck` binary that calls `/health`, smoke test)
- **Boundary rules:**
  - Every ARK route follows one sequence:
    1. A non-`ark:/` path goes to `diagnose_non_ark_path`, with no Sentry report.
    2. `unquote`.
    3. A `tracer` span.
    4. `pre_validate_ark`.
    5. `parallel_executor.execute_parallel`.
    6. On exception: `classify_exception`, then `report_error_to_sentry`, then `error_response`.

    Enforcement: `review`.
  - The catch-all `redirect_bp` is registered last in `ark.py`, because it shadows every path registered after it. Enforcement: `docs-only`.
  - Routes read settings only through `req.app.config.settings` and `req.app.config.rust_settings`. There is no typed accessor. Enforcement: `docs-only`.
  - `GET` and `HEAD` on `/<ark>` answer identically (status and `Location`), as FAIR Signposting requires. Enforcement: `static-analysis` (`tests/test_redirect_head.py`).
- **Durable state:**
  - `app.config.settings` (Python `ArkUrlSettings`) and `app.config.rust_settings` (Rust settings, or `None`). The only writers are `server()` and `reload_config()` in `ark.py`.
  - On a failed Rust reload, `reload_config()` keeps the old Rust settings but replaces the Python ones, so the two can drift apart.
  - Sanic forks its workers, so `/reload` refreshes only the worker that receives it. This is inferred from the code, not verified.
- **Fingerprint:** `05a248b7ab41`

### python-resolution

- **Paths:** `ark_resolver/ark_url.py`, `ark_resolver/check_digit.py`, `tests/test_ark_url.py`, `tests/test_check_digit.py`, `tests/ark-registry.ini`, `tests/__init__.py`
- **Purpose:** The authoritative ARK logic, whose result users actually receive. It covers parsing, check digits, redirect-URL templating, and conversion between ARKs and IRIs.
- **Key entities:** `ArkUrlSettings`, `ArkUrlInfo`, `ArkUrlFormatter`, `ArkUrlException`, `VersionMismatchException`, `VersionZeroNotAllowedException`, `add_check_digit_and_escape`, `unescape_and_validate_uuid`, `CheckDigitException`, `calculate_check_digit`
- **Public interface:**
  - `ArkUrlSettings(config)`, built by `ark.load_settings()`; `ark.py` also reads its `.config` and `.top_config` for `/config`, `/reload` and the server address.
  - `ArkUrlInfo(settings, ark_id)` with `.to_redirect_url()`, `.to_resource_iri()` and `.get_timestamp()`. `.to_resource_iri()` raises `ArkUrlException` for a project or top-level ARK, which names no resource.
  - `ArkUrlFormatter(settings)` with `.resource_iri_to_ark_id()` (`/convert`) and `.resource_iri_to_ark_url()` (CLI); `.format_ark_url()` is internal.
  - `check_digit.is_valid()` and `check_digit.calculate_check_digit()`.
  - The exception types, plus a bare `KeyError` for a project missing from the registry. The routes' error classification depends on them.
- **Local-context kit:** `ark_resolver/ark_url.py`, `ark_resolver/check_digit.py`, `tests/test_ark_url.py`, `tests/test_check_digit.py`, `tests/test_redirect_parity.py`, `tests/test_convert_parity.py`, `tests/ark-registry.ini`
- **Depends on:** none (stdlib only)
- **Used by:** http-service (`ark.py`, `routes/`, `error_diagnostics.py`), shadow-bridge (`ark_url_rust.py` reuses `ArkUrlException`; the parity tests call both implementations)
- **Boundary rules:**
  - It never imports `ark_resolver._rust`. Keeping this rule is what keeps the shadow comparison independent. Enforcement: `docs-only`.
  - A project or top-level ARK is rejected by `ArkUrlInfo.to_resource_iri()`, so neither `/convert` nor the CLI turns it into an IRI with a missing resource ID; Rust mirrors this with `ArkUrlInfoError::ResourceIdRequired`. Enforcement: `static-analysis` (`tests/test_convert_parity.py`, which checks that both sides raise, not the exception type).
- **Durable state:** None. Settings are parsed from the registry by `ark.load_settings()` (http-service).
- **Fingerprint:** `1fee798decef`

### shadow-bridge

- **Paths:** `ark_resolver/ark_url_rust.py`, `ark_resolver/check_digit_rust.py`, `ark_resolver/parallel_execution.py`, `tests/test_ark_url_rust.py`, `tests/test_check_digit_rust.py`, `tests/test_redirect_parity.py`, `tests/test_convert_parity.py`, `tests/test_http_registry_rust.py`, `tests/test_sentry_fingerprinting.py`
- **Purpose:**
  - Holds the Python-facing wrappers over the Rust extension.
  - Runs Python and Rust on the same input and compares the results.
  - Reports mismatches to OTel spans and Sentry without ever changing the response.
- **Key entities:** `ParallelExecutor`, `parallel_executor`, `execute_parallel`, `ComparisonResult`, `ParallelExecutionResult`, `add_to_span`, `track_with_sentry`, `ark_url_rust`, `check_digit_rust`
- **Public interface:**
  - `parallel_executor.execute_parallel(op, python_fn, rust_fn)`, followed by `add_to_span` and `track_with_sentry`.
  - Re-exported Rust `ArkUrlInfo`, `ArkUrlFormatter`, `ArkUrlSettings` and the two UUID functions. Only `unescape_and_validate_uuid` maps a Rust `ValueError` to `ArkUrlException`; `add_check_digit_and_escape` passes errors through.
  - Exception types differ from the served module: Rust `ArkUrlInfo` raises `ArkUrlException`, Rust `ArkUrlFormatter` raises `ValueError`, and `check_digit_rust.py` defines its own `CheckDigitException`. The parity tests compare whether each side raised, not the type.
  - `check_digit_rust.py` exposes the six check-digit functions; only its tests call it.
- **Local-context kit:** `ark_resolver/parallel_execution.py`, `ark_resolver/ark_url_rust.py`, `ark_resolver/check_digit_rust.py`, `src/lib.rs`, `tests/test_redirect_parity.py`, `tests/BUILD.bazel`, `docs/learnings/integration-issues/pyo3-rust-python-shadow-execution-parity.md`
- **Depends on:** python-resolution, rust-adapters
- **Used by:** http-service (`routes/redirect.py` and `routes/convert.py` only)
- **Boundary rules:**
  - `execute_parallel` returns the Python result and re-raises a Python exception. A Rust error or mismatch never reaches a user. Enforcement: `structure`.
  - It catches `BaseException` around the Rust call, because PyO3's `PanicException` is not an `Exception`, and re-raises `KeyboardInterrupt` and `SystemExit`. Enforcement: `review`.
  - Sentry events are fingerprinted `["shadow", op, comparison]`, not one issue per ARK. Enforcement: `static-analysis` (`test_sentry_fingerprinting.py`).
- **Durable state:**
  - The `parallel_executor` module singleton holds per-worker counters, which are not persisted.
  - Parity coverage: redirect is compared by `test_redirect_parity.py`, and convert step by step, including the rejected project and top-level ARKs, by `test_convert_parity.py`.
  - Each `tests/test_*.py` runs as its own Bazel `py_test` (glob in `tests/BUILD.bazel`, entry point `tests/pytest_main.py`). `test_http_registry_rust` fetches from `raw.githubusercontent.com`; it is tagged `requires-network` and `external`, so it runs in every `just pytest` but is never served from cache.
- **Fingerprint:** `0de937ce1048`

### rust-core

- **Paths:** `src/core/**`
- **Purpose:** The hexagonal Rust domain for the capabilities migrated so far: check digit, UUID processing, settings, ARK URL info, and ARK URL formatting. It is organised as domain, errors, ports and use cases.
- **Key entities:** `SettingsManager`, `SettingsWithRegexes`, `SettingsRegistry`, `ArkConfig`, `ConfigurationProvider`, `ArkUrlInfoProcessor`, `ArkUrlFormatterService`, `ArkUuidProcessor`, `CheckDigitValidator`, `SettingsError`, `ArkUrlInfoError`, `ark_path_regex`
- **Public interface:**
  - Use cases and port traits: `ConfigurationProvider`, `EnvironmentProvider`, `RegexProvider`, `FileSystemProvider`, `ArkUrlParsingPort`, `ConfigurationPort`, `TemplatePort`, `UuidGenerationPort`, `ArkUrlFormatterPort`.
  - Errors.
  - The domain types that ports return.
  - Built as the crate `ark_resolver_core` (`//src:core`, root `src/core/lib.rs`); adapters reach it as `ark_resolver_core::…`.
  - Everything is `pub`; nothing is `pub(crate)`.
- **Local-context kit:** `src/core/use_cases/settings_manager.rs`, `src/core/ports/settings.rs`, `src/core/domain/settings.rs`, `src/core/errors/settings.rs`, `src/core/use_cases/ark_url_info_processor.rs`, `src/BUILD.bazel`, `docs/adr/0001-adopt-hexagonal-architecture.md`
- **Depends on:** none (crates: the `deps` of `//src:core`)
- **Used by:** rust-adapters
- **Boundary rules:**
  - `src/core` never imports `crate::adapters`, `pyo3`, `reqwest` or any crate outside the `deps` of `//src:core`. Enforcement: `structure` (the core is its own crate, so such an import fails `bazel build //src:core`).
  - `src/core` never uses `std::fs` or `std::env`; file, environment and HTTP access go through ports. Enforcement: `review` (`REVIEW.md`; a `deps` list cannot ban parts of std).
  - One capability per file name across `domain/`, `errors/`, `ports/` and `use_cases/`. Enforcement: `docs-only`.
- **Durable state:** None. `SettingsWithRegexes` is built only by `SettingsManager::load_settings`, `load_minimal_settings` and `reload_settings`. `SettingsRepository` has no implementation.
- **Fingerprint:** `28a4851b3430`

### rust-adapters

- **Paths:** `src/adapters/**`, `src/lib.rs`
- **Purpose:**
  - The PyO3 module `_rust` and its classes.
  - The infrastructure providers (file system, HTTP registry fetch, environment, INI parsing) that implement the core's ports.
  - Composition of the use cases by hand.
  - Compiled into `ark_resolver/_rust.so` by Bazel's `pyo3_extension` `//:_rust` (root `BUILD.bazel`, owned by build-and-delivery) with feature `pyo3`; the `pyo3` crate is injected by the registered `rust_pyo3_toolchain`, and the Linux build links llvm libunwind statically.
- **Key entities:** `fn _rust`, `ArkUrlSettings`, `load_settings`, `PyArkUrlInfo`, `ArkUrlFormatter`, `FileSystemConfigurationProvider`, `HttpConfigurationProvider`, `EnvironmentVariableProvider`, `IniProcessor`, `initialize_debug_tracing`, `TRACING_INITIALIZED`, `log_environment_variables`
- **Public interface:**
  - Only the `_rust` Python ABI registered in `src/lib.rs`:
    - check-digit functions
    - UUID functions
    - `load_settings` and `ArkUrlSettings`
    - `ArkUrlInfo` and `ArkUrlFormatter`
    - `initialize_debug_tracing` and `log_environment_variables`
  - `mod adapters` is private.
- **Local-context kit:** `src/lib.rs`, `src/adapters/pyo3/settings.rs`, `src/adapters/pyo3/ark_url_info.rs`, `src/adapters/file_system/settings.rs`, `src/adapters/http/mod.rs`, `src/adapters/environment/settings.rs`, `ark_resolver/ark_url_rust.py`
- **Depends on:** rust-core
- **Used by:** shadow-bridge, http-service
- **Boundary rules:**
  - A new Python-visible function or class is registered by hand in `fn _rust` and re-exported from a `*_rust.py` wrapper. Enforcement: `docs-only`.
  - Adapters reach into core domain internals directly: `parsing::*_regex` from `environment`, a domain `ArkUrlInfo` wrapped in `pyo3/ark_url_info.rs`, and `SettingsWithRegexes` fields. These are recorded as current state, not as a sanctioned pattern.
  - Adapter-to-adapter coupling:
    - `file_system` delegates to `http` for `http(s)` registries.
    - `pyo3/settings` composes `environment` and `file_system`.
  - The core's test mocks (`ports::settings::tests`) are `#[cfg(test)]` in `ark_resolver_core` and not visible to adapter tests. Enforcement: `structure`.
  - `FileSystemProvider` in `file_system/settings.rs` has no production wiring; only its tests construct it (`#[allow(dead_code)]`). Enforcement: `docs-only`.
- **Durable state:**
  - The only static is `TRACING_INITIALIZED` (`std::sync::Once`).
  - Each `ArkUrlSettings::new()` builds its own tokio runtime and fetches the registry itself, independently of the Python fetch. That means two fetches per load or reload.
- **Fingerprint:** `64e590d048b1`

### build-and-delivery

- **Paths:** `MODULE.bazel`, `MODULE.bazel.lock`, `BUILD.bazel`, `src/BUILD.bazel`, `tests/BUILD.bazel`, `.bazelrc`, `.bazelversion`, `.bazelignore`, `bazel/**`, `platforms/**`, `tools/**`, `Cargo.Bazel.lock`, `flake.nix`, `flake.lock`, `.envrc`, `version.txt`, `.python-version`, `docker-compose.yml`, `justfile`, `pyproject.toml`, `uv.lock`, `.github/**`, `.gitignore`, `.editorconfig`, `.git-blame-ignore-revs`, `.commitlintrc.yml`, `.claude/**`, `eng.yaml`, `tests/smoke_test.rs`, `tests/interpreter_path_test.py`, `tests/pytest_main.py`
- **Purpose:**
  - Bazel is the only build path: builds the PyO3 extension (`pyo3_extension`), runs the Rust and Python tests, and builds the distroless OCI image with `rules_oci`.
  - PR gates: `check.yml` (rustfmt and clippy, ruff and pyright, and commitlint-rs over every commit of the PR), `test.yml` (with the Docker Scout compare and CVE scan, skipped on Dependabot PRs), `security.yml` (`cargo-audit`, `pip-audit`, dependency review), `readiness.yml` (the dasch-specs readiness regression check) and `claude-review.yml` (on-demand `@claude review`).
  - release-please versioning from `version.txt` (release-type `simple`).
  - Docker Hub publishing, the Jenkins deploy webhooks, the Docker Scout SBOM and environment records, and Sentry release finalization (`publish.yml`).
- **Key entities:** `//:_rust`, `//src:core`, `//src:core_unit_tests`, `//:ark_resolver`, `//:ark_resolver_bin`, `//:image`, `//:image_load`, `//:image_push`, `//tools/healthcheck`, `just test`, `just pytest`, `just pycheck`, `just smoke-test`, `just docker-build`, `just image-check`, `just image-tag-check`, `just audit`, `just crates-repin`, `just healthcheck`, `just commit-lint`, `just setup`, `docker-image-tag`, `tools/workspace_status.sh`, `check.yml`, `test.yml`, `security.yml`, `publish.yml`, `readiness.yml`, `claude-review.yml`
- **Public interface:**
  - The `just` recipes.
  - The image `daschswiss/ark-resolver:<version>-<shortsha>` (or `<version>` alone when `HEAD` sits exactly on a git tag). The version comes from `version.txt`; the scheme is defined once in `tools/workspace_status.sh` and read back by `justfile`'s `docker-image-tag`. `latest` is loaded locally by `just docker-build` but is never pushed to Docker Hub.
  - `//:image`'s `oci_image` entrypoint: an explicit, hermetic interpreter path (no shell in the distroless base) running `ark_resolver_bin` with the default `cmd` argument `-s`. `tests/interpreter_path_test.py` enforces that justfile's hand-copied interpreter path matches this entrypoint.
  - `/app/healthcheck` (`//tools/healthcheck`): the container healthcheck deployments declare as `["CMD", "/app/healthcheck"]`; exits 0 only when `/health` answers `{"status": "ok"}`. `just healthcheck` runs it against a local server.
- **Local-context kit:** `justfile`, `MODULE.bazel`, `BUILD.bazel`, `pyproject.toml`, `.github/workflows/test.yml`, `.github/workflows/publish.yml`, `.github/workflows/security.yml`
- **Depends on:**
  - http-service (it runs it, and `/app/healthcheck` calls its `/health`) and project-docs (`claude-review.yml` reads `CLAUDE.md`, `CONVENTIONS.md` and `REVIEW.md`; `eng.yaml` lists `CLAUDE.md`, `CONVENTIONS.md` and `CONTEXT.md` as conventions).
  - Remote-owned: `dasch-swiss/dasch-specs` (`readiness.yml` runs its check from `main`, unpinned).
  - External: Docker Hub, `gcr.io/distroless/cc-debian13` (digest-pinned), Jenkins webhooks, Sentry releases, the Bazel Central Registry, crates.io, PyPI.
- **Used by:** none
- **Boundary rules:**
  - The version lives in `version.txt` (release-type `simple`). `pyproject.toml` stays at `0.1.0`. Enforcement: `review` (release-please writes `version.txt`; nothing checks that `pyproject.toml` is left alone).
  - A new Rust source file is added to the explicit `//src:core_srcs` (under `src/core/`) or `//src:srcs` (adapters and `src/lib.rs`) list in `src/BUILD.bazel`; Python modules and `tests/test_*.py` are globbed. Enforcement: `structure` (the build fails on an unlisted module).
  - Bazel is the only build path. No `cargo`, `maturin` or `Dockerfile` build files exist in this repo (`just audit` runs `cargo-audit` over `Cargo.Bazel.lock`, the one sanctioned exception). Enforcement: `review`.
  - The interpreter path in `BUILD.bazel`'s `oci_image` entrypoint is hand-copied into justfile (`IMAGE_PYTHON`); both must agree. Enforcement: `static-analysis` (`tests/interpreter_path_test.py`).
  - Every commit is a Conventional Commit with a type from `.commitlintrc.yml`, the enforced list; `CONVENTIONS.md` repeats it with each type's meaning, and both change together. Enforcement: `static-analysis` for the commits (`check.yml` commit-lint), `review` for keeping the two lists in step.
  - The commitlint-rs version CI installs (`COMMITLINT_VERSION` in `check.yml`) equals the one in the `flake.lock`-pinned nixpkgs that `just commit-lint` uses locally. Enforcement: `review`.
  - `.editorconfig` repeats ruff's and rustfmt's indent and line-length settings and must not contradict them. Enforcement: `review`.
- **Durable state:**
  - Release state: `version.txt`, `.github/release-please/manifest.json` and `CHANGELOG.md`. The only writer is release-please.
  - Deployment is outside this repo, reached through `JENKINS_*` webhooks.
- **Fingerprint:** `a4d154046a61`

### project-docs

- **Paths:** `README.md`, `CLAUDE.md`, `CONVENTIONS.md`, `REVIEW.md`, `CONTEXT.md`, `.env.example`, `CHANGELOG.md`, `LICENSE`, `SECURITY.md`, `docs/**`
- **Purpose:** Documentation for users, operators and agents. `CLAUDE.md` is the orientation file, `CONVENTIONS.md` and `REVIEW.md` are the work-phase and review-phase rule cards, `.env.example` is the environment-variable reference; plus the ADRs, specs and learnings.
- **Key entities:** `ADR-0001`, `ADR-0002`, `log-schema`, `docs/specs/`
- **Public interface:** `README.md` (CLI, routes, deployment, healthcheck), `CLAUDE.md` (agent orientation and spec conventions; `@`-imports `CONVENTIONS.md`), `CONVENTIONS.md` (coding conventions), `REVIEW.md` (review checks and skip list), `CONTEXT.md` (domain vocabulary), `.env.example` (every environment variable with its default), `SECURITY.md` (how to report a vulnerability), `docs/adr/`
- **Local-context kit:** `CLAUDE.md`, `CONVENTIONS.md`, `REVIEW.md`, `README.md`, `.env.example`, `CONTEXT.md`, `docs/adr/README.md`
- **Depends on:** none
- **Used by:** build-and-delivery (`claude-review.yml` reads `CLAUDE.md`, `CONVENTIONS.md` and `REVIEW.md`; `eng.yaml` lists the conventions files; `pyproject.toml` uses `README.md` as the package readme)
- **Boundary rules:**
  - `docs/specs/` is a sink: a spec may reference out, but nothing outside `docs/specs/` references into it. Check: `grep -rnE "docs/specs/[0-9]{4}" --exclude-dir=specs --exclude-dir=.git .` returns nothing. Enforcement: `review`.
  - A new or renamed environment variable is added to `.env.example`; `README.md` and `CLAUDE.md` only point to it. Enforcement: `review` (`REVIEW.md`).
  - `CLAUDE.md` stays an orientation file: coding conventions live in `CONVENTIONS.md` and review checks in `REVIEW.md`, not repeated in `CLAUDE.md`. Enforcement: `docs-only`.
  - `docs/log-schema.md` describes a schema that no code emits. Treat it as a target, not a description.
- **Durable state:**
  - `CHANGELOG.md`, written only by release-please.
  - `docs/adr/README.md`, the ADR index, updated by hand with each new ADR (copied from `docs/adr/template.md`). Enforcement: `docs-only`.
  - `ARCH-MAP.md` belongs to no component; only `/dune:dune-map` writes it.
- **Fingerprint:** `b060f2d931c7`

## Cross-cutting concerns

- **Configuration.** `ARK_*` environment variables are read twice, once by Python `ark.load_settings()` and once by Rust `EnvironmentVariableProvider`. The code-side inventory is the `EnvVarDefinition` table in `src/adapters/environment/env_logger.rs`. A new variable goes into each loader that reads it, into that table when Rust reads or logs it, and into `.env.example`.
- **The registry.** `ARK_REGISTRY` is a path or an `http(s)` URL (production and staging: raw GitHub from `dasch-swiss/ark-resolver-data`). Python and Rust each parse it separately. `tests/ark-registry.ini` is the fixture for every test.
- **Observability.**
  - Sentry is Python-only (`init_tracing_and_sentry`).
  - The OTel TracerProvider is set when `tracing.py` is imported, and exports only to Sentry or the console.
  - Rust logs through `tracing` via `initialize_debug_tracing`.
- **No comments.** Python and Rust code holds no comments, including docstrings. What a comment would say goes to a test, a type, a name, `CONTEXT.md` or an ADR (`CONVENTIONS.md`).

## Conventions

- **Local-context kit budget:** ≤7 files per component. Enforcement: `docs-only`.
- **Dependency direction (Python):** `http-service → shadow-bridge → {python-resolution, rust-adapters}`. `python-resolution` never imports `_rust`. Enforcement: `docs-only`. ruff `TID` is enabled with no `banned-api`, so this could be promoted to `static-analysis`.
- **Dependency direction (Rust):** `rust-adapters → rust-core`. The core never imports adapters or `pyo3` (ADR-0001). Enforcement: `structure` (`//src:core` is its own crate and its `deps` hold neither).
- **Python is authoritative until migration phase 2 (`CONVENTIONS.md`: Rust becomes user-facing):**
  - New resolution behaviour is implemented in `python-resolution` and in `rust-core` plus `rust-adapters`.
  - It is wrapped in a `*_rust.py` module and run through `execute_parallel`.
  - It lands with a comparative parity test.

  Enforcement: `review` (the `claude-review.yml` prompt).
- **Routes and `python-resolution` reach the Rust extension only through `*_rust.py` wrappers**, so served code stays independent of the shadow implementation. `ark.py`'s start-up calls (`load_settings`, `initialize_debug_tracing`, `log_environment_variables`), tests and `tools/image_check.py` import `_rust` directly: none of them is served resolution logic, and a wrapper re-exporting them would change no coupling. Enforcement: `docs-only`.
- **Wiring:**
  - A new route is a Blueprint module in `ark_resolver/routes/`, registered in `ark.py` before `redirect_bp`.
  - A new Rust export is registered in `fn _rust`.

  Both are registered by hand. Enforcement: `docs-only`.
- **Agent workflow:** present a plan before changing code, and ask about test coverage (`CLAUDE.md`). Enforcement: `docs-only`.

### Banned constructs

| Locally attractive pattern | Why it couples globally | Supported alternative | Enforcement |
|---|---|---|---|
| Serving the Rust result from a route | It bypasses the shadow contract, so a Rust divergence reaches users unnoticed | Keep `execute_parallel`, which returns the Python result; Phase 2 changes it in one place | `structure` |
| `import ark_resolver._rust` in a route or in `python-resolution` | Couples authoritative code to the shadow implementation and breaks the independent comparison | Import from `ark_url_rust.py` or `check_digit_rust.py` | `docs-only` |
| Assigning `app.config.settings` or `rust_settings` outside `server()` or `reload_config()` | A second writer means Python and Rust settings can diverge silently | Call `reload_config()` | `docs-only` |
| `pyo3` (or another crate outside `//src:core`'s `deps`) in `src/core` | Violates ADR-0001; the core can no longer be tested or reused without Python | Add a port in `src/core/ports` and implement it in `src/adapters` | `structure` |
| `std::env` or `std::fs` in `src/core` | Violates ADR-0001; hidden I/O makes the core untestable without the environment | Add a port in `src/core/ports` and implement it in `src/adapters` | `review` |
