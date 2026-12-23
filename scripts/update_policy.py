"""Offline update policy model. No transport, installer, keys or signature bypass."""
from dataclasses import dataclass
import re

BASE = "https://releases.sorola.fi/sorocrypt"
ENDPOINTS = {p: f"{BASE}/{p}/latest.json" for p in ("android", "desktop")}
CHANNELS = ("alpha", "beta", "stable")
PACKAGES = {
    "android-arm64-v8a": ("android", "apk"),
    "android-armeabi-v7a": ("android", "apk"),
    "android-x86_64": ("android", "apk"),
    "linux-x86_64": ("desktop", "AppImage"),
    "windows-x86_64": ("desktop", "nsis"),
}


def version(text):
    """Deliberately narrow SemVer subset for project-generated releases."""
    number = r"(0|[1-9][0-9]{0,8})"
    match = re.fullmatch(rf"{number}\.{number}\.{number}(?:-(alpha|beta)(?:\.{number})?)?", text)
    if not match:
        raise ValueError("invalid version")
    a, b, c, channel, sequence = match.groups()
    return int(a), int(b), int(c), CHANNELS.index(channel or "stable"), int(sequence or 0)


@dataclass(frozen=True)
class VerifiedCandidate:
    # Construct only after independent verification of signed metadata and payload.
    target: str
    kind: str
    release: str
    channel: str
    identifier: str
    signer: str
    version_code: int


def eligible(candidate, *, target, channel, installed, highest_seen, signer, installed_code):
    if target not in PACKAGES or not signer or channel not in CHANNELS:
        return False
    platform, kind = PACKAGES[target]
    if (candidate.target, candidate.kind, candidate.channel, candidate.identifier,
        candidate.signer) != (target, kind, channel, "fi.sorola.sorocrypt", signer):
        return False
    try:
        proposed = version(candidate.release)
        if proposed[3] != CHANNELS.index(channel) or proposed <= max(version(installed), version(highest_seen)):
            return False
    except (ValueError, TypeError):
        return False
    return platform != "android" or (type(candidate.version_code) is int and candidate.version_code > installed_code)
