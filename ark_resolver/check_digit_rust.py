#!/usr/bin/env python3

# Copyright © 2021 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0


from ark_resolver._rust import calculate_check_digit as _calculate_check_digit
from ark_resolver._rust import calculate_modulus as _calculate_modulus
from ark_resolver._rust import is_valid as _is_valid
from ark_resolver._rust import to_check_digit as _to_check_digit
from ark_resolver._rust import to_int as _to_int
from ark_resolver._rust import weighted_value as _weighted_value


class CheckDigitException(Exception):
    def __init__(self, message: str) -> None:
        self.message = message


def is_valid(code: str) -> bool:
    return _is_valid(code)


def calculate_check_digit(code: str) -> str:
    return _calculate_check_digit(code)


def calculate_modulus(code: str, includes_check_digit: bool) -> int:
    return _calculate_modulus(code, includes_check_digit)


def weighted_value(char_value: int, right_pos: int) -> int:
    return _weighted_value(char_value, right_pos)


def to_int(char: str) -> int:
    if len(char) != 1:
        raise CheckDigitException(f"Expected single character, got: '{char}'")
    return _to_int(char)


def to_check_digit(char_value: int) -> str:
    return _to_check_digit(char_value)
