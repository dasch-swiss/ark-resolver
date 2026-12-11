import os
import time

from sanic import Blueprint
from sanic import HTTPResponse
from sanic import Request
from sanic import json

health_bp = Blueprint("health", url_prefix="/health")

start_time = time.time()


async def check_database() -> str:
    return "ok"


async def check_external_api() -> str:
    return "ok"


@health_bp.get("/")
async def health(_: Request) -> HTTPResponse:
    db_status = await check_database()
    api_status = await check_external_api()

    return json(
        {
            "status": "ok",
            "version": os.getenv("VERSION", "0.1.0"),
            "build": os.getenv("GIT_COMMIT_HASH", "unknown"),
            "uptime": int(time.time() - start_time),
            "dependencies": {"database": db_status, "external_api": api_status},
        }
    )
