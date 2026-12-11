#!/usr/bin/env python3

# Copyright © 2015 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0

import base64
import re
import uuid
from configparser import ConfigParser
from configparser import SectionProxy
from string import Template
from urllib import parse

import ark_resolver.check_digit as check_digit_py

TIMESTAMP_LENGTH = 8


class ArkUrlSettings:
    def __init__(self, config: ConfigParser) -> None:
        self.config = config
        self.top_config = config["DEFAULT"]
        self.dsp_ark_version = 1
        self.project_id_pattern = "([0-9A-Fa-f]{4})"
        self.uuid_pattern = "([A-Za-z0-9_=]+)"
        self.project_id_regex = re.compile("^" + self.project_id_pattern + "$")
        self.resource_iri_regex = re.compile("^http://rdfh.ch/" + self.project_id_pattern + "/([A-Za-z0-9_-]+)$")
        self.resource_int_id_factor = 982451653

        self.ark_path_pattern = (
            "ark:/"
            + self.top_config["ArkNaan"]
            + "/([0-9]+)(?:/"
            + self.project_id_pattern
            + "(?:/"
            + self.uuid_pattern
            + "(?:/"
            + self.uuid_pattern
            + r")?(?:\.([0-9]{8}T[0-9]{6,15}Z))?)?)?"
        )
        self.ark_path_regex = re.compile("^" + self.ark_path_pattern + "$")
        self.ark_url_regex = re.compile("^https?://" + self.top_config["ArkExternalHost"] + "/" + self.ark_path_pattern + "$")

        self.v0_ark_path_pattern = (
            "ark:/" + self.top_config["ArkNaan"] + r"/([0-9A-Fa-f]{4})-([A-Za-z0-9]+)-[A-Za-z0-9]+(?:\.([0-9]{6,8}))?"
        )
        self.v0_ark_path_regex = re.compile("^" + self.v0_ark_path_pattern + "$")
        self.v0_ark_url_regex = re.compile("^https?://" + self.top_config["ArkExternalHost"] + "/" + self.v0_ark_path_pattern + "$")


class ArkUrlException(Exception):
    def __init__(self, message: str) -> None:
        self.message = message


class VersionZeroNotAllowedException(ArkUrlException):
    pass


class VersionMismatchException(ArkUrlException):
    pass


class UnknownProjectException(ArkUrlException):
    def __init__(self, project_id: str) -> None:
        self.project_id = project_id
        self.message = f"Project '{project_id}' is not registered in the ARK resolver."


class ArkUrlInfo:
    def __init__(self, settings: ArkUrlSettings, ark_id: str) -> None:
        self.settings = settings

        match = settings.ark_path_regex.match(ark_id)

        if match:
            self.url_version = int(match.group(1))
        else:
            match = settings.v0_ark_path_regex.match(ark_id)

            if match is not None:
                self.url_version = 0

        if match is None:
            raise ArkUrlException(f"Invalid ARK ID: {ark_id}")

        if self.url_version == settings.dsp_ark_version:
            if match.group(2) is not None:
                self.project_id = match.group(2).upper()
            else:
                self.project_id = None
            escaped_resource_id_with_check_digit = match.group(3)

            if escaped_resource_id_with_check_digit is not None:
                self.resource_id = unescape_and_validate_uuid(ark_url=ark_id, escaped_uuid=escaped_resource_id_with_check_digit)

                escaped_value_id_with_check_digit = match.group(4)

                if escaped_value_id_with_check_digit is not None:
                    self.value_id = unescape_and_validate_uuid(ark_url=ark_id, escaped_uuid=escaped_value_id_with_check_digit)
                else:
                    self.value_id = None  # type: ignore[assignment]

                self.timestamp = match.group(5)
            else:
                self.resource_id = None  # type: ignore[assignment]
                self.value_id = None  # type: ignore[assignment]
                self.timestamp = None
        elif self.url_version == 0:
            project_id = match.group(1).upper()
            self.project_id = project_id
            self.resource_id = match.group(2)
            self.value_id = None  # type: ignore[assignment]

            submitted_timestamp = match.group(3)

            if submitted_timestamp is None or len(submitted_timestamp) < TIMESTAMP_LENGTH:
                self.timestamp = None
            else:
                self.timestamp = submitted_timestamp

            project_config = self._project_section(project_id)

            if not project_config.getboolean("AllowVersion0"):
                raise VersionZeroNotAllowedException(f"Invalid ARK ID (version 0 not allowed): {ark_id}")
        else:
            raise VersionMismatchException(
                f"Invalid ARK ID {ark_id}. The version of the ARK ID doesn't match the version defined in the settings."
            )

        self.template_dict = {
            "url_version": self.url_version,
            "project_id": self.project_id,
            "resource_id": self.resource_id,
            "timestamp": self.timestamp,
        }

    def _project_section(self, project_id: str) -> SectionProxy:
        if project_id not in self.settings.config:
            raise UnknownProjectException(project_id)
        return self.settings.config[project_id]

    def get_timestamp(self) -> str | None:

        if self.url_version == 0 and self.timestamp is not None:
            return f"{self.timestamp}T000000Z"
        else:
            return self.timestamp

    def to_redirect_url(self) -> str:
        project_id = self.project_id
        if project_id is None:
            return self.settings.top_config["TopLevelObjectUrl"]
        else:
            project_config = self._project_section(project_id)
            return self.to_dsp_redirect_url(project_config)

    def to_resource_iri(self) -> str:
        project_id = self.project_id
        if project_id is None:
            raise ArkUrlException("Project ID is required for resource IRI generation")
        if self.resource_id is None:
            raise ArkUrlException("Resource ID is required for resource IRI generation")
        project_config = self._project_section(project_id)
        resource_iri_template = Template(project_config["DSPResourceIri"])

        template_dict = self.template_dict.copy()
        template_dict["host"] = project_config["Host"]

        if self.url_version == 0:
            generic_namespace_url = uuid.NAMESPACE_URL
            dasch_uuid_ns = uuid.uuid5(generic_namespace_url, "https://dasch.swiss")
            resource_id = template_dict["resource_id"]
            dsp_iri = base64.urlsafe_b64encode(uuid.uuid5(dasch_uuid_ns, resource_id).bytes).decode("utf-8")  # type: ignore[arg-type]
            dsp_iri = dsp_iri[:-2]
            template_dict["resource_id"] = dsp_iri

        return resource_iri_template.substitute(template_dict)

    def to_dsp_redirect_url(self, project_config: SectionProxy) -> str:
        resource_iri_template = Template(project_config["DSPResourceIri"])
        project_iri_template = Template(project_config["DSPProjectIri"])

        template_dict = self.template_dict.copy()
        template_dict["host"] = project_config["Host"]

        if self.resource_id is None:
            request_template = Template(project_config["DSPProjectRedirectUrl"])
            template_dict["project_host"] = project_config["ProjectHost"]
        elif self.value_id is None:
            if self.timestamp is None:
                request_template = Template(project_config["DSPResourceRedirectUrl"])
            else:
                request_template = Template(project_config["DSPResourceVersionRedirectUrl"])
        elif self.value_id:
            template_dict["value_id"] = self.value_id
            if self.timestamp is None:
                request_template = Template(project_config["DSPValueRedirectUrl"])
            else:
                request_template = Template(project_config["DSPValueVersionRedirectUrl"])

        if self.url_version == 0:
            res_iri = self.to_resource_iri()
            template_dict["resource_id"] = res_iri.split("/")[-1]

        resource_iri = resource_iri_template.substitute(template_dict)
        url_encoded_resource_iri = parse.quote(resource_iri, safe="")
        template_dict["resource_iri"] = url_encoded_resource_iri

        project_iri = project_iri_template.substitute(template_dict)
        url_encoded_project_iri = parse.quote(project_iri, safe="")
        template_dict["project_iri"] = url_encoded_project_iri

        return request_template.substitute(template_dict)


def add_check_digit_and_escape(uuid: str) -> str:
    check_digit = check_digit_py.calculate_check_digit(uuid)
    uuid_with_check_digit = uuid + check_digit

    return uuid_with_check_digit.replace("-", "=")


def unescape_and_validate_uuid(ark_url: str, escaped_uuid: str) -> str:
    unescaped_uuid = escaped_uuid.replace("=", "-")

    if not check_digit_py.is_valid(unescaped_uuid):
        raise ArkUrlException(f"Invalid ARK ID: {ark_url}")

    return unescaped_uuid[0:-1]


class ArkUrlFormatter:
    def __init__(self, settings: ArkUrlSettings) -> None:
        self.settings = settings

    def resource_iri_to_ark_id(self, resource_iri: str, timestamp: str | None = None) -> str:
        match = self.settings.resource_iri_regex.match(resource_iri)

        if match is None:
            raise ArkUrlException("Invalid resource IRI: {}".format(resource_iri))

        project_id = match.group(1)
        resource_id = match.group(2)

        esc_res_id = add_check_digit_and_escape(resource_id)

        res = f"ark:/{self.settings.top_config['ArkNaan']}/{self.settings.dsp_ark_version}/{project_id}/{esc_res_id}"

        if timestamp is not None:
            res = res + f".{timestamp}"

        return res

    def resource_iri_to_ark_url(self, resource_iri: str, value_id: str | None = None, timestamp: str | None = None) -> str:
        match = self.settings.resource_iri_regex.match(resource_iri)

        if match is None:
            raise ArkUrlException("Invalid resource IRI: {}".format(resource_iri))

        project_id = match.group(1)
        resource_id = match.group(2)
        escaped_resource_id_with_check_digit = add_check_digit_and_escape(resource_id)

        if value_id is not None:
            escaped_value_id_with_check_digit = add_check_digit_and_escape(value_id)
        else:
            escaped_value_id_with_check_digit = None

        return self.format_ark_url(
            project_id=project_id,
            resource_id_with_check_digit=escaped_resource_id_with_check_digit,
            value_id_with_check_digit=escaped_value_id_with_check_digit,
            timestamp=timestamp,
        )

    def format_ark_url(
        self, project_id: str, resource_id_with_check_digit: str, value_id_with_check_digit: str | None, timestamp: str | None
    ) -> str:
        if self.settings.top_config.getboolean("ArkHttpsProxy"):
            protocol = "https"
        else:
            protocol = "http"

        url = "{}://{}/ark:/{}/{}/{}/{}".format(
            protocol,
            self.settings.top_config["ArkExternalHost"],
            self.settings.top_config["ArkNaan"],
            self.settings.dsp_ark_version,
            project_id,
            resource_id_with_check_digit,
        )

        if value_id_with_check_digit is not None:
            url += "/" + value_id_with_check_digit

        if timestamp is not None:
            url += "." + timestamp

        return url
