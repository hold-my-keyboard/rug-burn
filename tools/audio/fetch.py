#!/usr/bin/env python3
"""Downloads finished generations into captures/sounds_raw/ and keeps a list of them.

    tools/audio/fetch.py STATUS.json [STATUS.json ...]

STATUS.json is a saved reply of the ElevenLabs connector's `creative_get_flow_run_status`. The links in it
work for two days. `captures/sounds_raw/takes.json` maps every generation id to its prompt and settings;
the catalogue finds the takes of a sound by the prompt. When which word is spoken goes into
`<generation id>.words.json`, from a transcription or from the voice itself.
"""

import json
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "captures" / "sounds_raw"
TAKES = RAW / "takes.json"
# Links are data from outside: only this host is ever contacted.
HOST = "https://elevenlabsusercontent.com/"


def settings_of(media):
    wanted = {"Duration": "seconds", "Prompt influence": "influence", "Loop": "loop"}
    found = {}
    for item in media.get("settings", []):
        if item.get("label") in wanted:
            found[wanted[item["label"]]] = item["value"]
    return found


def download(job):
    """None when the file is there, else what went wrong."""
    url, path = job
    if path.exists() and path.stat().st_size > 0:
        return None
    request = urllib.request.Request(url, headers={"User-Agent": "sound-library-builder"})
    try:
        with urllib.request.urlopen(request, timeout=60) as reply:
            data = reply.read()
    except OSError as error:
        return f"{path.stem}: {error}"
    path.write_bytes(data)
    return None


def spoken_words(transcript):
    """[word, start, end] for every spoken word: directions in square brackets are not spoken."""
    words, direction = [], False
    for word in transcript["words"]:
        text = word["text"].strip()
        if not text or word.get("type", "word") != "word":
            continue
        direction = direction or text.startswith("[")
        if not direction:
            words.append([text, word["start"], word["end"]])
        direction = direction and not text.endswith("]")
    return words


def main(files):
    takes = json.loads(TAKES.read_text()) if TAKES.exists() else {}
    jobs, waiting, unlinked, failed = [], 0, 0, []
    for name in files:
        reply = json.loads(Path(name).read_text())
        media = {m["generation_id"]: m for m in reply.get("media", [])}
        for transcript in reply.get("transcripts", []):
            # The link to the audio names the generation. Without one, the text does.
            url = transcript.get("source", {}).get("url", "")
            same = [i for i, take in takes.items() if len(take["prompt"]) > 99 and transcript["text"].startswith(take["prompt"][:150])]
            source = url.split("?")[0].split("/")[-2] if url else (same or [""])[0]
            if source.isalnum():
                (RAW / f"{source}.words.json").write_text(json.dumps(spoken_words(transcript)))
        for generation in reply.get("generations", []):
            if generation.get("model_id") == "iterator" or generation.get("modality") == "text":
                continue
            ident, status = generation["id"], generation["status"]
            if status != "completed":
                if status in ("failed", "error"):
                    failed.append(ident)
                else:
                    waiting += 1
                continue
            url = generation.get("content_url") or generation.get("thumbnail_url")
            if not url:
                # A reply carries at most 20 links per session.
                unlinked += 1
                continue
            if not url.startswith(HOST) or not ident.isalnum():
                failed.append(ident)
                continue
            takes[ident] = {
                "prompt": generation.get("prompt", ""),
                "model": generation["model_id"],
                "seconds": generation.get("duration_secs"),
                "credits": generation.get("price", {}).get("credits"),
                # The day on this computer's clock, as the licence record wants it.
                "date": datetime.fromtimestamp(generation["created_at_unix_ms"] / 1000).date().isoformat(),
                **settings_of(media.get(ident, {})),
            }
            jobs.append((url, RAW / f"{ident}.mp3"))
            if words := media.get(ident, {}).get("words"):
                (RAW / f"{ident}.words.json").write_text(json.dumps(spoken_words({"words": words})))
    RAW.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(8) as pool:
        refused = [error for error in pool.map(download, jobs) if error]
    TAKES.write_text(json.dumps(takes, indent=1, sort_keys=True))
    print(f"{len(jobs) - len(refused)} files, {waiting} not finished, {unlinked} without link, {len(failed)} failed {failed}, {len(takes)} takes in all")
    for error in refused:
        print(error)


if __name__ == "__main__":
    main(sys.argv[1:])
