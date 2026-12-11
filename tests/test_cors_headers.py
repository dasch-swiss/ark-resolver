# Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0


import asyncio

from sanic import HTTPResponse

from ark_resolver.ark import add_cors_headers


def test_cors_header_allows_any_origin() -> None:
    res = HTTPResponse()

    asyncio.run(add_cors_headers(None, res))  # type: ignore[arg-type]

    assert res.headers["Access-Control-Allow-Origin"] == "*"


def test_cors_header_does_not_reflect_the_request_origin() -> None:
    res = HTTPResponse()

    asyncio.run(add_cors_headers(None, res))  # type: ignore[arg-type]

    assert res.headers["Access-Control-Allow-Origin"] == "*"
    assert "Access-Control-Allow-Credentials" not in res.headers
