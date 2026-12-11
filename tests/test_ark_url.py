import os

import pytest

from ark_resolver import ark
from ark_resolver.ark_url import ArkUrlException
from ark_resolver.ark_url import ArkUrlFormatter
from ark_resolver.ark_url import ArkUrlInfo
from ark_resolver.ark_url import UnknownProjectException


@pytest.fixture(scope="module")
def settings():
    os.environ["ARK_REGISTRY"] = "tests/ark-registry.ini"
    return ark.load_settings()


def test_ark_url_formatter_to_url(settings):
    ark_url_formatter = ArkUrlFormatter(settings)
    resource_iri = "http://rdfh.ch/0001/cmfk1DMHRBiR4-_6HXpEFA"
    ark_url = ark_url_formatter.resource_iri_to_ark_url(resource_iri=resource_iri)
    assert ark_url == "https://ark.example.org/ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn"

    ark_url = ark_url_formatter.resource_iri_to_ark_url(resource_iri=resource_iri, timestamp="20180604T085622513Z")
    assert ark_url == "https://ark.example.org/ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn.20180604T085622513Z"

    value_id = "pLlW4ODASumZfZFbJdpw1g"
    ark_url = ark_url_formatter.resource_iri_to_ark_url(resource_iri=resource_iri, value_id=value_id)
    assert ark_url == "https://ark.example.org/ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn/pLlW4ODASumZfZFbJdpw1gu"

    ark_url = ark_url_formatter.resource_iri_to_ark_url(resource_iri=resource_iri, value_id=value_id, timestamp="20180604T085622513Z")
    assert ark_url == "https://ark.example.org/ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn/pLlW4ODASumZfZFbJdpw1gu.20180604T085622513Z"


def test_ark_url_formatter_to_id(settings):
    ark_url_formatter = ArkUrlFormatter(settings)

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/0002-779b9990a0c3f-6e")
    resource_iri = ark_url_info.to_resource_iri()
    timestamp = ark_url_info.get_timestamp()
    ark_id_v1 = ark_url_formatter.resource_iri_to_ark_id(resource_iri, timestamp)
    assert ark_id_v1 == "ark:/00000/1/0002/Ef9heHjPWDS7dMR_gGax2Q0"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/0002-779b9990a0c3f-6e.20190129")
    resource_iri = ark_url_info.to_resource_iri()
    timestamp = ark_url_info.get_timestamp()
    ark_id_v1 = ark_url_formatter.resource_iri_to_ark_id(resource_iri, timestamp)
    assert ark_id_v1 == "ark:/00000/1/0002/Ef9heHjPWDS7dMR_gGax2Q0.20190129T000000Z"


def test_ark_url_info_redirect_top_level_object(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://dasch.swiss"


def test_ark_url_info_redirect_project(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0003")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://meta.dasch.swiss/projects/0003"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0004")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://other-meta.dasch.swiss/projects/0004"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0006")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://other-meta.dasch.swiss/projects/0006"


def test_ark_url_case_insensitive_project(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/080E")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://meta.dasch.swiss/projects/080E"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/080e")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://meta.dasch.swiss/projects/080E"


def test_ark_url_info_redirect_resource(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0001/cmfk1DMHRBiR4-_6HXpEFA"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0001/cmfk1DMHRBiR4-_6HXpEFA"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn.20180604T085622513Z")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0001/cmfk1DMHRBiR4-_6HXpEFA?version=20180604T085622513Z"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn.20180604T085622Z")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0001/cmfk1DMHRBiR4-_6HXpEFA?version=20180604T085622Z"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0005/0_sWRg5jT3S0PLxakX9ffg1")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resources/0005/0_sWRg5jT3S0PLxakX9ffg"


def test_ark_url_info_redirect_value(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0005/SQkTPdHdTzq_gqbwj6QR=AR/=SSbnPK3Q7WWxzBT1UPpRgo")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resources/0005/SQkTPdHdTzq_gqbwj6QR-A/-SSbnPK3Q7WWxzBT1UPpRg"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBiR4=_6HXpEFAn/pLlW4ODASumZfZFbJdpw1gu.20180604T085622Z")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0001/cmfk1DMHRBiR4-_6HXpEFA/pLlW4ODASumZfZFbJdpw1g?version=20180604T085622Z"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0005/SQkTPdHdTzq_gqbwj6QR=AR/=SSbnPK3Q7WWxzBT1UPpRgo")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resources/0005/SQkTPdHdTzq_gqbwj6QR-A/-SSbnPK3Q7WWxzBT1UPpRg"


def test_ark_url_info_redirect_salsah_ark(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/0002-779b9990a0c3f-6e")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0002/Ef9heHjPWDS7dMR_gGax2Q"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/0002-779b9990a0c3f-6e.20190129")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/0002/Ef9heHjPWDS7dMR_gGax2Q?version=20190129"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/080e-76bb2132d30d6-0")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/080E/-iFD-q9xVUWzCaM7lDaLpg"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/080e-76bb2132d30d6-0.20190129")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/080E/-iFD-q9xVUWzCaM7lDaLpg?version=20190129"

    ark_url_info = ArkUrlInfo(settings, "ark:/00000/080e-76bb2132d30d6-0.2019111")
    redirect_url = ark_url_info.to_redirect_url()
    assert redirect_url == "http://app.dasch.swiss/resource/080E/-iFD-q9xVUWzCaM7lDaLpg"


def test_conversion_to_resource_iri_with_ark_version_0(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/0002-751e0b8a-6.2021519")
    resource_iri = ark_url_info.to_resource_iri()
    assert resource_iri == "http://rdfh.ch/0002/70aWaB2kWsuiN6ujYgM0ZQ"


def test_conversion_to_resource_iri_with_ark_version_1(settings):
    ark_url_info = ArkUrlInfo(settings, "ark:/00000/1/0002/0_sWRg5jT3S0PLxakX9ffg1.20210712T074927466631Z")
    resource_iri = ark_url_info.to_resource_iri()
    assert resource_iri == "http://rdfh.ch/0002/0_sWRg5jT3S0PLxakX9ffg"


def test_unknown_project_on_redirect_is_not_a_key_error(settings):
    info = ArkUrlInfo(settings, "ark:/00000/1/0113")
    with pytest.raises(UnknownProjectException) as exc_info:
        info.to_redirect_url()
    assert exc_info.value.project_id == "0113"


def test_unknown_project_on_convert_is_not_a_key_error(settings):
    info = ArkUrlInfo(settings, "ark:/00000/1/0113/cmfk1DMHRBiR4=_6HXpEFAn")
    with pytest.raises(UnknownProjectException) as exc_info:
        info.to_resource_iri()
    assert exc_info.value.project_id == "0113"


def test_unknown_v0_project_is_not_a_key_error(settings):
    with pytest.raises(UnknownProjectException) as exc_info:
        ArkUrlInfo(settings, "ark:/00000/0113-779b9990a0c3f-6e")
    assert exc_info.value.project_id == "0113"


def test_missing_template_option_stays_a_key_error():
    os.environ["ARK_REGISTRY"] = "tests/ark-registry.ini"
    local_settings = ark.load_settings()
    local_settings.config.remove_option("0001", "Host")
    info = ArkUrlInfo(local_settings, "ark:/00000/1/0001")
    with pytest.raises(KeyError):
        info.to_redirect_url()


def test_reject_ark_with_wrong_digit(settings):
    rejected = False
    try:
        ArkUrlInfo(settings, "ark:/00000/1/0001/cmfk1DMHRBir4=_6HXpEFAn")
    except ArkUrlException:
        rejected = True
    assert rejected
