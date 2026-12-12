"""Shared HTTP settings for the mt2mx test tools."""

import os
from typing import Dict


def api_headers() -> Dict[str, str]:
    """Return authentication headers configured through the environment."""
    api_key = os.environ.get("MT2MX_API_KEY")
    bearer_token = os.environ.get("MT2MX_BEARER_TOKEN")

    if api_key and bearer_token:
        raise ValueError("Set only one of MT2MX_API_KEY or MT2MX_BEARER_TOKEN")
    if api_key:
        return {"x-api-key": api_key}
    if bearer_token:
        return {"Authorization": f"Bearer {bearer_token}"}
    return {}