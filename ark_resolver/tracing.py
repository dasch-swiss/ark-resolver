import os

from opentelemetry import trace
from opentelemetry.propagate import set_global_textmap
from opentelemetry.sdk.trace import TracerProvider
from opentelemetry.sdk.trace.export import ConsoleSpanExporter
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from sentry_sdk.integrations.opentelemetry import SentryPropagator
from sentry_sdk.integrations.opentelemetry import SentrySpanProcessor

provider = TracerProvider()

provider.add_span_processor(SentrySpanProcessor())

if os.environ.get("ARK_TRACING_CONSOLE", "FALSE").lower() == "true":
    console_exporter = ConsoleSpanExporter()
    provider.add_span_processor(SimpleSpanProcessor(console_exporter))

set_global_textmap(SentryPropagator())

trace.set_tracer_provider(provider)

tracer = trace.get_tracer("ark-resolver")
