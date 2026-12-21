#!/usr/bin/env python3
"""
Incremental ElevenLabs v4 -> Opus mono 24 kbps hero voice generator.

Usage:
  python3 scripts/voices/generate.py --dry-run
  ELEVENLABS_API_KEY=... python3 scripts/voices/generate.py --hero napoleon
  ELEVENLABS_API_KEY=... python3 scripts/voices/generate.py --archetypes
  ELEVENLABS_API_KEY=... python3 scripts/voices/generate.py --reroll napoleon:threat_1
  ELEVENLABS_API_KEY=... python3 scripts/voices/generate.py --out-dir dist/voices-r2

Design rules:
  - Reads ELEVENLABS_API_KEY from environment only (never committed or echoed).
  - Skips disabled heroes from assets/geo_entities.json automatically.
  - Uses scripts/voices/lock.json (SHA-1 of voice_id, model_id, text, settings)
    so re-running only regenerates new or edited lines.
  - Normalizes every clip to -16 LUFS and encodes Opus mono 24 kbps via ffmpeg.
  - Emits compact manifest.json (only files present on disk) + local preview.html.
"""
from __future__ import annotations

import argparse
import hashlib
import html
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MANIFEST_SRC = ROOT / "scripts" / "voices" / "heroes.json"
LOCK_PATH = ROOT / "scripts" / "voices" / "lock.json"
CATALOG_PATH = ROOT / "assets" / "geo_entities.json"
DEFAULT_OUT_DIR = ROOT / "assets" / "audio" / "voices"
COST_PER_1K_CHARS_USD = 0.08
PLACEHOLDER_VOICE = "REPLACE_WITH_VOICE_ID"


def load_enabled_hero_ids() -> tuple[set[str], set[str]]:
    data = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
    entities = data["entities"] if isinstance(data, dict) and "entities" in data else data
    enabled: set[str] = set()
    disabled: set[str] = set()
    for ent in entities:
        if not isinstance(ent, dict) or not ent.get("hero"):
            continue
        if ent["hero"].get("enabled", True):
            enabled.add(ent["id"])
        else:
            disabled.add(ent["id"])
    return enabled, disabled


def iter_clip_specs(entry: dict) -> list[tuple[str, str]]:
    lines = entry.get("lines", {})
    out: list[tuple[str, str]] = []
    if isinstance(lines.get("select"), str) and lines["select"].strip():
        out.append(("select", lines["select"].strip()))
    for kind in ("greet", "threat", "celebrate", "help", "annoyed"):
        variants = lines.get(kind, [])
        if isinstance(variants, list):
            for idx, text in enumerate(variants):
                if isinstance(text, str) and text.strip():
                    out.append((f"{kind}_{idx}", text.strip()))
    if isinstance(lines.get("death"), str) and lines["death"].strip():
        out.append(("death", lines["death"].strip()))
    return out


def line_hash(voice_id: str, model_id: str, text: str, settings: dict) -> str:
    payload = json.dumps(
        {
            "voice_id": voice_id,
            "model_id": model_id,
            "text": text,
            "voice_settings": settings,
        },
        sort_keys=True,
        ensure_ascii=False,
    ).encode("utf-8")
    return hashlib.sha1(payload).hexdigest()


def encode_opus(raw_mp3: Path, out_opus: Path, bitrate: str, lufs: float) -> None:
    out_opus.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-i",
            str(raw_mp3),
            "-af",
            f"loudnorm=I={lufs}:TP=-1.5:LRA=11",
            "-c:a",
            "libopus",
            "-b:a",
            bitrate,
            "-ac",
            "1",
            "-vbr",
            "on",
            str(out_opus),
        ],
        check=True,
    )


def synthesize(api_key: str, voice_id: str, model_id: str, text: str, settings: dict) -> bytes:
    req = urllib.request.Request(
        f"https://api.elevenlabs.io/v1/text-to-speech/{voice_id}",
        data=json.dumps(
            {
                "text": text,
                "model_id": model_id,
                "voice_settings": settings,
            }
        ).encode("utf-8"),
        headers={
            "xi-api-key": api_key,
            "Content-Type": "application/json",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        detail = err.read().decode("utf-8", errors="replace")[:300]
        raise RuntimeError(f"ElevenLabs HTTP {err.code}: {detail}") from err


def build_manifest_and_preview(config: dict, out_dir: Path, enabled_ids: set[str]) -> None:
    manifest: dict = {
        "version": 1,
        "codec": "opus",
        "archetypes": {},
        "heroes": {},
    }
    preview_sections: list[str] = []

    def collect(section: str, group_id: str, entry: dict) -> None:
        folder = out_dir / ("_archetypes" if section == "archetypes" else group_id)
        rel_prefix = f"_archetypes/{group_id}" if section == "archetypes" else group_id
        clips: dict[str, str] = {}
        cards: list[str] = []
        for clip_key, text in iter_clip_specs(entry):
            opus_path = (out_dir / rel_prefix / f"{clip_key}.opus") if section == "archetypes" else (folder / f"{clip_key}.opus")
            if not opus_path.exists():
                continue
            rel = opus_path.relative_to(out_dir).as_posix()
            kb = opus_path.stat().st_size / 1024.0
            clips[clip_key] = rel
            cards.append(
                f'<div class="card">'
                f'<div class="tag">{html.escape(clip_key)}</div>'
                f'<div class="line">{html.escape(text)}</div>'
                f'<audio controls preload="none" src="{html.escape(rel)}"></audio>'
                f'<div class="meta">{kb:.1f} KB</div>'
                f"</div>"
            )
        if section == "archetypes":
            if clips:
                manifest["archetypes"][group_id] = {"clips": clips}
        else:
            manifest["heroes"][group_id] = {
                "lang": entry.get("lang", "en"),
                "fallback": entry.get("fallback_archetype"),
                "clips": clips,
            }
        if cards:
            preview_sections.append(
                f'<section><h2>{html.escape(group_id)} '
                f'<span class="sub">({html.escape(section[:-1])}, {len(cards)} clips)</span></h2>'
                f'<div class="grid">{"".join(cards)}</div></section>'
            )

    for aid, entry in config.get("archetypes", {}).items():
        collect("archetypes", aid, entry)
    for hid, entry in config.get("heroes", {}).items():
        if hid not in enabled_ids:
            continue
        collect("heroes", hid, entry)

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    if preview_sections:
        page = (
            "<!doctype html><html lang='en'><head><meta charset='utf-8'/>"
            "<title>Shadows of War — Hero Voices Preview</title>"
            "<style>"
            "body{margin:0;padding:24px;background:#0d1117;color:#eef2f6;font-family:system-ui,sans-serif}"
            "h1{color:#f0b84b;margin:0 0 18px}h2{margin:24px 0 10px;font-size:18px}"
            ".sub{color:#8fa0b5;font-size:12px;font-weight:400}"
            ".grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:10px}"
            ".card{background:#161c26;border:1px solid #2b3545;border-radius:10px;padding:10px;display:flex;flex-direction:column;gap:6px}"
            ".tag{color:#f0b84b;font-size:11px;font-weight:700}"
            ".line{font-size:12px;color:#dbe4ef;background:#1f2836;padding:6px 8px;border-radius:6px;font-family:ui-monospace,monospace}"
            "audio{width:100%;height:34px}.meta{color:#8fa0b5;font-size:11px}"
            "</style></head><body><h1>Hero Voices Preview</h1>"
            + "".join(preview_sections)
            + "</body></html>"
        )
        (out_dir / "preview.html").write_text(page, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="Incremental ElevenLabs v4 hero voice generator")
    parser.add_argument("--hero", action="append", default=[], help="Generate specific hero ID(s)")
    parser.add_argument("--archetypes", action="store_true", help="Generate fallback archetypes")
    parser.add_argument("--reroll", action="append", default=[], help="Force regenerate <id>:<clip_key>")
    parser.add_argument("--dry-run", action="store_true", help="Print plan and cost estimate without calling API")
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR, help="Output folder for .opus files")
    parser.add_argument("--include-disabled", action="store_true", help="Allow disabled heroes from catalog")
    args = parser.parse_args()

    config = json.loads(MANIFEST_SRC.read_text(encoding="utf-8"))
    meta = config.get("_meta", {})
    model_id = meta.get("model_id", "eleven_v4")
    bitrate = meta.get("bitrate", "24k")
    lufs = float(meta.get("loudness_lufs", -16))
    default_settings = meta.get("default_voice_settings", {})

    enabled_ids, disabled_ids = load_enabled_hero_ids()
    lock: dict[str, str] = json.loads(LOCK_PATH.read_text(encoding="utf-8")) if LOCK_PATH.exists() else {}
    reroll_set = set(args.reroll)

    targets: list[tuple[str, str, dict]] = []
    if args.archetypes or (not args.hero and not args.reroll):
        for aid, entry in config.get("archetypes", {}).items():
            targets.append(("archetypes", aid, entry))

    hero_filter = set(args.hero)
    for item in reroll_set:
        if ":" in item:
            hero_filter.add(item.split(":", 1)[0])

    skipped_disabled: list[str] = []
    for hid, entry in config.get("heroes", {}).items():
        if hero_filter and hid not in hero_filter:
            continue
        if hid in disabled_ids and not args.include_disabled:
            skipped_disabled.append(hid)
            continue
        if hid not in enabled_ids and not args.include_disabled:
            print(f"WARN unknown hero id in heroes.json (not in geo_entities.json): {hid}", file=sys.stderr)
            continue
        targets.append(("heroes", hid, entry))

    # Build job list
    jobs: list[tuple[str, str, str, str, str, dict, str, Path]] = []
    missing_voice_ids: list[str] = []
    for section, item_id, entry in targets:
        voice_id = str(entry.get("voice_id", "")).strip()
        if not voice_id or voice_id == PLACEHOLDER_VOICE:
            missing_voice_ids.append(item_id)
            continue
        settings = {**default_settings, **entry.get("voice_settings", {})}
        out_subdir = (args.out_dir / "_archetypes" / item_id) if section == "archetypes" else (args.out_dir / item_id)
        for clip_key, text in iter_clip_specs(entry):
            lock_key = f"{item_id}:{clip_key}"
            if args.reroll and lock_key not in reroll_set:
                continue
            digest = line_hash(voice_id, model_id, text, settings)
            opus_path = out_subdir / f"{clip_key}.opus"
            if lock_key not in reroll_set and lock.get(lock_key) == digest and opus_path.exists():
                continue
            jobs.append((section, item_id, clip_key, voice_id, text, settings, digest, opus_path))

    total_chars = sum(len(j[4]) for j in jobs)
    est_usd = (total_chars / 1000.0) * COST_PER_1K_CHARS_USD
    print(f"Enabled heroes in catalog: {len(enabled_ids)} | Disabled skipped: {len(disabled_ids)}")
    if skipped_disabled:
        print(f"Skipped disabled in heroes.json: {', '.join(skipped_disabled)}")
    if missing_voice_ids:
        print(f"Pending voice_id (skipped): {', '.join(missing_voice_ids)}")
    print(f"Jobs to synthesize: {len(jobs)} clips | {total_chars} chars | est. ${est_usd:.3f} USD ({model_id})")

    if args.dry_run:
        return 0
    if not jobs:
        build_manifest_and_preview(config, args.out_dir, enabled_ids)
        print("Nothing new to synthesize; manifest & preview refreshed.")
        return 0

    api_key = os.environ.get("ELEVENLABS_API_KEY", "").strip()
    if not api_key:
        print("ERROR: set ELEVENLABS_API_KEY in your environment.", file=sys.stderr)
        return 1

    tmp_dir = ROOT / ".cache" / "voices-tmp"
    tmp_dir.mkdir(parents=True, exist_ok=True)
    for idx, (section, item_id, clip_key, voice_id, text, settings, digest, opus_path) in enumerate(jobs, 1):
        mp3_path = tmp_dir / f"{item_id}_{clip_key}.mp3"
        audio_bytes = synthesize(api_key, voice_id, model_id, text, settings)
        mp3_path.write_bytes(audio_bytes)
        encode_opus(mp3_path, opus_path, bitrate=bitrate, lufs=lufs)
        mp3_path.unlink(missing_ok=True)
        lock[f"{item_id}:{clip_key}"] = digest
        kb = opus_path.stat().st_size / 1024.0
        print(f"[{idx}/{len(jobs)}] OK {item_id}:{clip_key} -> {opus_path.relative_to(ROOT)} ({kb:.1f} KB)")

    LOCK_PATH.write_text(json.dumps(lock, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    build_manifest_and_preview(config, args.out_dir, enabled_ids)
    print(f"Done. Manifest: {args.out_dir / 'manifest.json'} | Preview: {args.out_dir / 'preview.html'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
