#!/usr/bin/env python3

# Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0


from ark_resolver._rust import ArkUrlFormatter  # type: ignore[import-untyped]
from ark_resolver._rust import ArkUrlInfo  # type: ignore[import-untyped]
from ark_resolver._rust import ArkUrlSettings  # type: ignore[import-untyped]
from ark_resolver._rust import add_check_digit_and_escape as rust_add_check_digit_and_escape  # type: ignore[import-untyped]
from ark_resolver._rust import unescape_and_validate_uuid as rust_unescape_and_validate_uuid  # type: ignore[import-untyped]
from ark_resolver.ark_url import ArkUrlException

TIMESTAMP_LENGTH = 8

__all__ = [
    "ArkUrlException",
    "ArkUrlFormatter",
    "ArkUrlInfo",
    "ArkUrlSettings",
    "add_check_digit_and_escape",
    "unescape_and_validate_uuid",
]


def add_check_digit_and_escape(uuid: str) -> str:
    return rust_add_check_digit_and_escape(uuid)


def unescape_and_validate_uuid(ark_url: str, escaped_uuid: str) -> str:
    try:
        return rust_unescape_and_validate_uuid(ark_url, escaped_uuid)
    except ValueError as e:
        raise ArkUrlException(str(e))


__all__ = ["ArkUrlException", "ArkUrlFormatter", "ArkUrlInfo", "add_check_digit_and_escape", "unescape_and_validate_uuid"]
