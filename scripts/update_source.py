#!/usr/bin/env python3
import hashlib
import json
import os
import sys
from datetime import datetime, timezone


def main() -> None:
    if len(sys.argv) < 5:
        print("Usage: update_source.py <source_json> <ipa_path> <version> <repo_slug>")
        sys.exit(1)

    source_path, ipa_path, version, repo_slug = sys.argv[1:5]
    if not os.path.isfile(ipa_path):
        print(f"Error: IPA file not found: {ipa_path}", file=sys.stderr)
        sys.exit(1)

    with open(source_path, "r", encoding="utf-8") as f:
        data = json.load(f)

    if not data.get("apps"):
        print(f"Error: No 'apps' entries found in {source_path}", file=sys.stderr)
        sys.exit(1)

    ipa_size = os.path.getsize(ipa_path)
    with open(ipa_path, "rb") as f:
        sha256 = hashlib.sha256(f.read()).hexdigest()

    ipa_name = os.path.basename(ipa_path)
    download_url = f"https://github.com/{repo_slug}/releases/download/v{version}/{ipa_name}"
    raw_icon = f"https://raw.githubusercontent.com/{repo_slug}/main/icon.png"
    repo_url = f"https://github.com/{repo_slug}"

    data["iconURL"] = raw_icon
    data["website"] = repo_url

    app = data["apps"][0]
    app["iconURL"] = raw_icon
    versions = [v for v in app.get("versions", []) if v.get("version") != version]
    versions.insert(
        0,
        {
            "version": version,
            "date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "localizedDescription": f"PureSport v{version} (Auto-Build)",
            "downloadURL": download_url,
            "size": ipa_size,
            "sha256": sha256,
            "minOSVersion": "15.0",
        },
    )
    app["versions"] = versions[:10]

    with open(source_path, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
        f.write("\n")

    print(f"Updated {source_path} with v{version} ({ipa_size} bytes)")


if __name__ == "__main__":
    main()
