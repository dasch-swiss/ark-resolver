#!/usr/bin/env python3

# Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0


import argparse
import configparser
import hashlib
import hmac
import os
import sys
from asyncio import sleep
from io import StringIO
from typing import Any

import requests
import sentry_sdk
from opentelemetry.trace import Status
from opentelemetry.trace import StatusCode
from sanic import HTTPResponse
from sanic import Request
from sanic import Sanic
from sanic import response
from sanic.log import logger

import ark_resolver.check_digit as check_digit_py
import ark_resolver.routes.convert
import ark_resolver.routes.health
import ark_resolver.routes.redirect
from ark_resolver import _rust  # type: ignore[attr-defined]
from ark_resolver._rust import load_settings as load_settings_rust  # type: ignore[attr-defined]
from ark_resolver.ark_url import ArkUrlException
from ark_resolver.ark_url import ArkUrlFormatter
from ark_resolver.ark_url import ArkUrlInfo
from ark_resolver.ark_url import ArkUrlSettings
from ark_resolver.error_diagnostics import sentry_before_send
from ark_resolver.tracing import tracer

Sanic.start_method = "fork"

app = Sanic("ark_resolver")

app.blueprint(ark_resolver.routes.health.health_bp)
app.blueprint(ark_resolver.routes.convert.convert_bp)
app.blueprint(ark_resolver.routes.redirect.redirect_bp)


@app.on_response
async def add_cors_headers(_: Request, res: HTTPResponse) -> None:
    res.headers["Access-Control-Allow-Origin"] = "*"


@app.before_server_start
async def init_tracing_and_sentry(_: Any) -> None:
    try:
        _rust.initialize_debug_tracing()
        logger.info("Debug tracing initialized for environment variable logging")
    except ImportError:
        logger.warning("Rust module not available, debug tracing initialization skipped")
    except (RuntimeError, ValueError) as e:
        logger.warning(f"Failed to initialize debug tracing: {e}")

    try:
        _rust.log_environment_variables()
        logger.info("Environment variables logged successfully")
    except ImportError:
        logger.warning("Rust module not available, skipping environment variables logging")
    except (RuntimeError, ValueError) as e:
        logger.warning(f"Failed to log environment variables: {e}")

    sentry_dsn = os.environ.get("ARK_SENTRY_DSN", None)
    sentry_debug_str = os.environ.get("ARK_SENTRY_DEBUG", "False")
    sentry_debug = sentry_debug_str.lower() in ("true", "1", "yes", "on")
    sentry_environment = os.environ.get("ARK_SENTRY_ENVIRONMENT", None)
    sentry_release = os.environ.get("ARK_SENTRY_RELEASE", None)
    if sentry_dsn:
        try:
            sentry_sdk.init(
                dsn=sentry_dsn,
                debug=sentry_debug,
                environment=sentry_environment,
                release=sentry_release,
                send_default_pii=True,
                traces_sample_rate=1.0,
                profiles_sample_rate=1.0,
                instrumenter="otel",
                before_send=sentry_before_send,
            )
            logger.info("Sentry initialized.")
        except (RuntimeError, ValueError, OSError) as e:
            logger.error(f"Failed to initialize Sentry: {e}")
    else:
        logger.info("ARK_SENTRY_DSN not set. Sentry will not be initialized.")


def get_safe_config() -> str:
    config_output = StringIO()
    app.config.settings.config.write(config_output)
    safe_config = configparser.ConfigParser()
    safe_config.read_string(config_output.getvalue())

    safe_config.remove_option("DEFAULT", "ArkGitHubSecret")

    safe_config_output = StringIO()
    safe_config.write(safe_config_output)
    return safe_config_output.getvalue()


@app.get("/config")
async def safe_config_get(_: Request) -> HTTPResponse:
    return response.text(get_safe_config())


@app.head("/config")
async def safe_config_head(_: Request) -> HTTPResponse:
    config_str = get_safe_config()

    headers = {"Content-Length": str(len(config_str)), "Content-Type": "text/plain; charset=utf-8"}

    return response.text("", headers=headers)


@app.post("/reload")
async def reload(req: Request) -> HTTPResponse:
    print(type(req))
    print(req)
    with tracer.start_as_current_span("reload") as span:
        span.set_attribute("request", "reload config")

        if "X-Hub-Signature" not in req.headers:
            return response.text("Unauthorized", status=401)

        signature_header = req.headers["X-Hub-Signature"]

        if not signature_header.startswith("sha1="):
            return response.text("Unauthorized", status=401)

        submitted_signature = signature_header.split("=")[1]

        secret = app.config.settings.top_config["ArkGitHubSecret"]
        computed_signature = hmac.new(secret.encode(), req.body, hashlib.sha1).hexdigest()

        if hmac.compare_digest(submitted_signature, computed_signature):
            reload_config()
            app.add_task(schedule_reload())
            span.set_status(Status(StatusCode.OK))
            return response.text("", status=204)
        else:
            span.set_status(Status(StatusCode.ERROR))
            return response.text("Unauthorized", status=401)


def server(settings: ArkUrlSettings) -> None:
    app.config.settings = settings

    try:
        app.config.rust_settings = load_settings_rust()
        logger.info("Rust settings cached at startup.")
    except Exception as e:  # noqa: BLE001
        logger.warning(f"Failed to load Rust settings at startup: {e}")
        app.config.rust_settings = None

    app.run(host=settings.top_config["ArkInternalHost"], port=settings.top_config.getint("ArkInternalPort"))


async def schedule_reload() -> None:
    await sleep(5 * 60)
    logger.info("Reloading config again.")
    reload_config()


def reload_config() -> None:
    settings = load_settings()
    app.config.settings = settings

    try:
        app.config.rust_settings = load_settings_rust()
        logger.info("Rust settings reloaded.")
    except Exception as e:  # noqa: BLE001
        logger.warning(f"Failed to reload Rust settings, keeping cached version: {e}")

    logger.info("Configuration reloaded.")


def load_settings() -> ArkUrlSettings:
    environment_vars = {
        "ArkExternalHost": os.environ.get("ARK_EXTERNAL_HOST", "ark.example.org"),
        "ArkInternalHost": os.environ.get("ARK_INTERNAL_HOST", "0.0.0.0"),
        "ArkInternalPort": os.environ.get("ARK_INTERNAL_PORT", "3336"),
        "ArkNaan": os.environ.get("ARK_NAAN", "00000"),
        "ArkHttpsProxy": os.environ.get("ARK_HTTPS_PROXY", "true"),
        "ArkGitHubSecret": os.environ.get("ARK_GITHUB_SECRET", ""),
    }

    config = configparser.ConfigParser(defaults=environment_vars)

    registry_path = os.environ.get("ARK_REGISTRY")
    if not registry_path:
        raise ValueError("ARK_REGISTRY environment variable is required")

    if registry_path.startswith("http"):
        registry_str = requests.get(registry_path, timeout=10).text
        config.read_string(registry_str, source=registry_path)
    else:
        config.read_file(open(registry_path))

    settings = ArkUrlSettings(config)

    return settings


def main() -> None:
    parser = argparse.ArgumentParser(description="Convert between DSP resource IRIs and ARK URLs.")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("-s", "--server", help="start server", action="store_true")
    group.add_argument("-i", "--iri", help="print the converted ARK URL from a given DSP resource IRI (add -v and -d optionally)")
    group.add_argument("-a", "--ark", help="print the converted DSP resource IRI (requires -r) or DSP URL from a given ARK ID")
    parser.add_argument("-r", "--resource", help="generate resource IRI", action="store_true")
    parser.add_argument("-v", "--value", help="value UUID (has to be provided with -i)")
    parser.add_argument("-d", "--date", help="DSP ARK timestamp (has to be provided with -i)")
    args = parser.parse_args()

    try:
        settings = load_settings()

        if args.server:
            server(settings)
        elif args.iri:
            print(ArkUrlFormatter(settings).resource_iri_to_ark_url(args.iri, args.value, args.date))
        elif args.ark:
            if args.resource:
                print(ArkUrlInfo(settings, args.ark).to_resource_iri())
            else:
                print(ArkUrlInfo(settings, args.ark).to_redirect_url())
        else:
            parser.print_help()
    except ArkUrlException as ex:
        print(ex.message)
        sys.exit(1)
    except check_digit_py.CheckDigitException as ex:
        print(ex.message)
        sys.exit(1)


if __name__ == "__main__":
    main()
