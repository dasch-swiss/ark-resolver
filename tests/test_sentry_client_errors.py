# Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0

"""Client ARK failures are not Sentry events. Server failures still are.

The production client reports them three ways: the logging integration (error
logs, including exc_info from parallel execution), sanic's logger for
"Invalid ARK ID" lines, and explicit capture_message / capture_exception calls.
"""

from __future__ import annotations

import asyncio
import json
import logging
import os
from collections.abc import Callable
from collections.abc import Coroutine
from http import HTTPStatus
from typing import TYPE_CHECKING
from typing import Any
from typing import cast
from unittest.mock import MagicMock
from unittest.mock import patch

import pytest
import sentry_sdk

if TYPE_CHECKING:
    from sentry_sdk._types import Event
    from sentry_sdk._types import Hint
from ark_resolver._rust import load_settings as load_settings_rust  # type: ignore[import-untyped]
from sanic import Sanic

from ark_resolver import ark
from ark_resolver.ark_url import ArkUrlException
from ark_resolver.ark_url import UnknownProjectException
from ark_resolver.ark_url import VersionMismatchException
from ark_resolver.check_digit import CheckDigitException
from ark_resolver.error_diagnostics import ArkErrorCode
from ark_resolver.error_diagnostics import ArkErrorDiagnostic
from ark_resolver.error_diagnostics import classify_exception
from ark_resolver.error_diagnostics import pre_validate_ark
from ark_resolver.error_diagnostics import report_error_to_sentry
from ark_resolver.error_diagnostics import sentry_before_send
from ark_resolver.parallel_execution import ParallelExecutor
from ark_resolver.routes.convert import convert_bp
from ark_resolver.routes.redirect import redirect_bp

_TEST_DSN = "https://public@o0.ingest.sentry.io/1"

_CLIENT_ERROR_PATHS = [
    "/ark:/00000/1/0001/invalid",
    "/ark:/00000/1/0113",
    "/ark:/00000/1/0113/cmfk1DMHRBiR4=_6HXpEFAn",
    "/ark:/00000/1/0001/cmfk1DMHRBir4=_6HXpEFAn",
    "/ark:/00000/1/ZZZZ",
    "/ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn.",
    "/favicon.ico",
    "/convert/ark:/00000/1/0001/invalid",
    "/convert/ark:/00000/1/0113/cmfk1DMHRBiR4=_6HXpEFAn",
    "/convert/ark:/00000/1/0001/cmfk1DMHRBir4=_6HXpEFAn",
    "/convert/not-an-ark",
]


def _labels(events: list[Event]) -> list[str]:
    labels: list[str] = []
    for event in events:
        values = (event.get("exception") or {}).get("values") or []
        exc_type = values[-1].get("type") if values else None
        logentry = event.get("logentry") or {}
        message = logentry.get("formatted") or event.get("message") or ""
        labels.append(f"{exc_type or 'log'}: {message}")
    return labels


def _has_exception(events: list[Event], exception_type: str) -> bool:
    for event in events:
        values = (event.get("exception") or {}).get("values") or []
        if any(value.get("type") == exception_type for value in values):
            return True
    return False


def _raise(exc: BaseException):
    def inner() -> None:
        raise exc

    return inner


def _ok() -> str:
    return "ok"


@pytest.fixture
def sentry_events():
    """Events the production before_send would keep. Nothing is sent on the network."""
    events: list[Event] = []

    def before_send(event: "Event", hint: "Hint") -> "Event | None":
        if sentry_before_send(event, hint) is not None:
            events.append(event)
        return None

    sentry_sdk.init(dsn=_TEST_DSN, before_send=before_send, traces_sample_rate=0)
    client = sentry_sdk.get_client()
    assert client.is_active()
    try:
        yield events
    finally:
        client.close()


@pytest.fixture(scope="module")
def app() -> Sanic:
    os.environ["ARK_REGISTRY"] = "tests/ark-registry.ini"
    test_app = Sanic("ark_resolver_sentry_test")
    test_app.blueprint(convert_bp)
    test_app.blueprint(redirect_bp)
    test_app.config.settings = ark.load_settings()
    test_app.config.rust_settings = load_settings_rust()
    return test_app


class TestReportErrorToSentry:
    """Explicit capture is the pre-validation path (no exception) and the classified-exception path."""

    @patch("ark_resolver.error_diagnostics.sentry_sdk")
    def test_client_diagnostics_are_not_captured(self, mock_sentry: MagicMock):
        diagnostics = [
            pre_validate_ark("ark:/72163/1/080E/short"),
            pre_validate_ark("ark:/72163/1/080E/Yw_JcLphScqZSPBFNJxtYg&lt;"),
            pre_validate_ark("ark:/72163/1/080E/"),
            classify_exception(UnknownProjectException("0113"), "ark:/72163/1/0113/x"),
            classify_exception(CheckDigitException("bad digit"), "ark:/x"),
            classify_exception(ArkUrlException("Invalid ARK ID: x"), "ark:/x"),
            classify_exception(VersionMismatchException("mismatch"), "ark:/x"),
        ]
        for diagnostic in diagnostics:
            assert diagnostic is not None
            assert diagnostic.http_status < HTTPStatus.INTERNAL_SERVER_ERROR
            report_error_to_sentry("redirect", diagnostic, diagnostic.ark_id, exception=ArkUrlException("x"))
            report_error_to_sentry("redirect", diagnostic, diagnostic.ark_id)

        mock_sentry.capture_exception.assert_not_called()
        mock_sentry.capture_message.assert_not_called()
        mock_sentry.push_scope.assert_not_called()

    @patch("ark_resolver.error_diagnostics.sentry_sdk")
    def test_server_diagnostic_is_captured(self, mock_sentry: MagicMock):
        mock_scope = MagicMock()
        mock_sentry.push_scope.return_value.__enter__ = MagicMock(return_value=mock_scope)
        mock_sentry.push_scope.return_value.__exit__ = MagicMock(return_value=False)
        diagnostic = ArkErrorDiagnostic(
            code=ArkErrorCode.MALFORMED_ARK,
            message="registry template is missing",
            hint="fix the registry",
            ark_id="ark:/00000/1/0001/abc",
            http_status=HTTPStatus.INTERNAL_SERVER_ERROR,
        )

        report_error_to_sentry("redirect", diagnostic, diagnostic.ark_id, exception=RuntimeError("boom"))

        mock_sentry.capture_exception.assert_called_once()
        mock_sentry.capture_message.assert_not_called()
        assert mock_scope.fingerprint == ["redirect", ArkErrorCode.MALFORMED_ARK.value]

        mock_sentry.reset_mock()
        mock_sentry.push_scope.return_value.__enter__ = MagicMock(return_value=mock_scope)
        mock_sentry.push_scope.return_value.__exit__ = MagicMock(return_value=False)
        report_error_to_sentry("convert", diagnostic, diagnostic.ark_id)
        mock_sentry.capture_message.assert_called_once_with(diagnostic.message, level="error")


def test_sentry_init_installs_the_client_error_filter(monkeypatch: pytest.MonkeyPatch):
    captured: dict[str, Any] = {}

    def fake_init(**kwargs: Any) -> None:
        captured.update(kwargs)

    monkeypatch.setattr("ark_resolver.ark.sentry_sdk.init", fake_init)
    monkeypatch.setenv("ARK_SENTRY_DSN", _TEST_DSN)
    # Sanic's listener decorator hides the original coroutine type.
    start = cast("Callable[[Any], Coroutine[Any, Any, None]]", ark.init_tracing_and_sentry)
    asyncio.run(start(None))
    assert captured["before_send"] is sentry_before_send


class TestBeforeSend:
    def test_drops_ark_url_exception_and_subclasses(self):
        event: Event = {"message": "Python execution failed"}
        cases = [
            (ArkUrlException, ArkUrlException("bad")),
            (UnknownProjectException, UnknownProjectException("0113")),
            (VersionMismatchException, VersionMismatchException("mismatch")),
        ]
        for exc_type, exc in cases:
            assert sentry_before_send(event, {"exc_info": (exc_type, exc, None)}) is None

    def test_keeps_key_error_and_unexpected_exceptions(self):
        event: Event = {"message": "Python execution failed"}
        for exc_type, exc in ((KeyError, KeyError("Host")), (RuntimeError, RuntimeError("boom"))):
            assert sentry_before_send(event, {"exc_info": (exc_type, exc, None)}) is event

    def test_keeps_events_with_no_exception(self):
        event: Event = {"message": "Failed to initialize Sentry"}
        assert sentry_before_send(event, {}) is event


class TestParallelExecutionLogging:
    def test_client_resolution_failures_are_warnings(self, caplog: pytest.LogCaptureFixture):
        log = logging.getLogger("test.parallel.client")
        executor = ParallelExecutor(logger=log)
        failures = [
            ArkUrlException("Invalid ARK ID: ark:/00000/1/nope"),
            UnknownProjectException("0001"),
            VersionMismatchException("version mismatch"),
            CheckDigitException("bad digit"),
        ]
        with caplog.at_level(logging.DEBUG, logger=log.name):
            for failure in failures:
                caplog.clear()
                with pytest.raises(type(failure)):
                    executor.execute_parallel("redirect", _raise(failure), _ok)
                assert not any(record.levelno >= logging.ERROR for record in caplog.records), failure
                assert any("Python execution failed" in record.message for record in caplog.records)

    def test_key_error_stays_an_error_log(self, caplog: pytest.LogCaptureFixture):
        log = logging.getLogger("test.parallel.keyerror")
        executor = ParallelExecutor(logger=log)
        with caplog.at_level(logging.DEBUG, logger=log.name):
            with pytest.raises(KeyError):
                executor.execute_parallel("redirect", _raise(KeyError("Host")), _ok)
        assert any(record.levelno >= logging.ERROR and "Python execution failed" in record.message for record in caplog.records)

    def test_unexpected_exception_stays_an_error_log(self, caplog: pytest.LogCaptureFixture):
        log = logging.getLogger("test.parallel.runtime")
        executor = ParallelExecutor(logger=log)
        with caplog.at_level(logging.DEBUG, logger=log.name):
            with pytest.raises(RuntimeError):
                executor.execute_parallel("redirect", _raise(RuntimeError("resolver blew up")), _ok)
        assert any(record.levelno >= logging.ERROR for record in caplog.records)


class TestLoggingIntegration:
    """The Sentry logging integration turns error logs into events. before_send is the backstop."""

    def test_logged_ark_exception_is_not_an_event(self, sentry_events: list[Event]):
        log = logging.getLogger("test.sentry.ark")
        try:
            raise UnknownProjectException("0001")
        except UnknownProjectException:
            log.error("Python execution failed for redirect: unknown", exc_info=True)
        assert sentry_events == [], _labels(sentry_events)

    def test_logged_key_error_is_an_event(self, sentry_events: list[Event]):
        log = logging.getLogger("test.sentry.key")
        try:
            raise KeyError("Host")
        except KeyError:
            log.error("Python execution failed for redirect: missing template", exc_info=True)
        assert _has_exception(sentry_events, "KeyError"), _labels(sentry_events)

    def test_logged_runtime_error_is_an_event(self, sentry_events: list[Event]):
        log = logging.getLogger("test.sentry.runtime")
        try:
            raise RuntimeError("resolver blew up")
        except RuntimeError:
            log.error("Python execution failed for redirect: boom", exc_info=True)
        assert _has_exception(sentry_events, "RuntimeError"), _labels(sentry_events)

    def test_invalid_ark_warning_is_not_an_event(self, sentry_events: list[Event]):
        log = logging.getLogger("sanic.root")
        log.warning("Invalid ARK ID (UUID_TOO_SHORT): ark:/00000/1/0001/invalid")
        assert sentry_events == [], _labels(sentry_events)


class TestHttpClientErrors:
    @pytest.mark.parametrize("path", _CLIENT_ERROR_PATHS)
    def test_client_error_is_not_reported(self, app: Sanic, sentry_events: list[Event], path: str):
        _, response = app.test_client.get(path, allow_redirects=False)
        assert HTTPStatus.BAD_REQUEST <= response.status < HTTPStatus.INTERNAL_SERVER_ERROR
        assert sentry_events == [], _labels(sentry_events)

    def test_unknown_project_is_a_404(self, app: Sanic, sentry_events: list[Event]):
        _, response = app.test_client.get("/ark:/00000/1/0113", allow_redirects=False)
        assert response.status == HTTPStatus.NOT_FOUND
        body = json.loads(response.body)
        assert body["error"]["code"] == "UNKNOWN_PROJECT"
        assert sentry_events == [], _labels(sentry_events)

    def test_unexpected_exception_is_reported(self, app: Sanic, sentry_events: list[Event], monkeypatch: pytest.MonkeyPatch):
        def explode(*_args: object, **_kwargs: object) -> None:
            raise RuntimeError("resolver blew up")

        monkeypatch.setattr("ark_resolver.routes.redirect.ArkUrlInfo", explode)
        _, response = app.test_client.get("/ark:/00000/1", allow_redirects=False)
        assert response.status >= HTTPStatus.INTERNAL_SERVER_ERROR
        assert _has_exception(sentry_events, "RuntimeError"), _labels(sentry_events)
