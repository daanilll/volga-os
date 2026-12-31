#!/bin/sh
# publish-update.sh — publish VolgaOS updates or universal patches to v_ups
set -e

# Never use a proxy for GitHub operations.
unset http_proxy https_proxy all_proxy HTTP_PROXY HTTPS_PROXY ALL_PROXY

REPO_DIR="/Users/danyay/hiko-os/v_ups"
GNUPG_HOME="/Users/danyay/.gnupg-volga"
GPG_KEY="B2FE1BF6F59A4B9F"

MODE=""
while [ $# -gt 0 ]; do
    case "$1" in
        --release) MODE="release"; shift ;;
        --patch) MODE="patch"; shift ;;
        --) shift; break ;;
        *) break ;;
    esac
done

if [ -z "$MODE" ]; then
    echo "Usage: $0 --release|--patch package.deb [package.deb ...]" >&2
    exit 1
fi

if [ $# -eq 0 ]; then
    echo "No .deb packages given." >&2
    exit 1
fi

if [ "$MODE" = "release" ]; then
    CHANNEL="lada"
else
    CHANNEL="universal"
fi

cd "$REPO_DIR"

for deb in "$@"; do
    if [ ! -f "$deb" ]; then
        echo "Missing package: $deb" >&2
        exit 1
    fi
    cp "$deb" "pool/$CHANNEL/"
done

# regenerate package index
dpkg-scanpackages --arch amd64 "pool/$CHANNEL" /dev/null > "dists/$CHANNEL/main/binary-amd64/Packages" 2>/dev/null || true
gzip -kf "dists/$CHANNEL/main/binary-amd64/Packages"

# regenerate and sign Release
apt-ftparchive \
  -o "APT::FTPArchive::Release::Origin=VolgaOS" \
  -o "APT::FTPArchive::Release::Label=VolgaOS" \
  -o "APT::FTPArchive::Release::Suite=$CHANNEL" \
  -o "APT::FTPArchive::Release::Codename=$CHANNEL" \
  -o "APT::FTPArchive::Release::Components=main" \
  -o "APT::FTPArchive::Release::Architectures=amd64" \
  release "dists/$CHANNEL" > "dists/$CHANNEL/Release"

GNUPGHOME="$GNUPG_HOME" gpg --batch --yes --pinentry-mode loopback --local-user "$GPG_KEY" --clearsign --output "dists/$CHANNEL/InRelease" "dists/$CHANNEL/Release"
GNUPGHOME="$GNUPG_HOME" gpg --batch --yes --pinentry-mode loopback --local-user "$GPG_KEY" --detach-sign --armor --output "dists/$CHANNEL/Release.gpg" "dists/$CHANNEL/Release"

# update JSON registry
python3 - "$MODE" "$@" <<'PY'
import json, subprocess, sys, datetime
mode = sys.argv[1]
debs = sys.argv[2:]
repo = "/Users/danyay/hiko-os/v_ups"
today = datetime.date.today().isoformat()

def field(deb, name):
    out = subprocess.check_output(["dpkg-deb", "-f", deb, name], text=True).strip()
    return out

if mode == "release":
    path = repo + "/releases.json"
    try:
        data = json.load(open(path))
    except Exception:
        data = []
    for deb in debs:
        pkg = field(deb, "Package")
        ver = field(deb, "Version")
        entry = {
            "id": pkg + "-" + ver,
            "name": pkg,
            "version": ver,
            "codename": "lada",
            "date": today,
            "channel": "lada",
            "notes": "Published via publish-update.sh --release",
            "packages": [pkg]
        }
        data = [x for x in data if x.get("id") != entry["id"]]
        data.append(entry)
    json.dump(data, open(path, "w"), indent=2)
    open(path, "a").write("\n")
else:
    path = repo + "/patches.json"
    try:
        data = json.load(open(path))
    except Exception:
        data = []
    for deb in debs:
        pkg = field(deb, "Package")
        ver = field(deb, "Version")
        entry = {
            "id": pkg + "-" + ver,
            "name": pkg,
            "version": ver,
            "channel": "universal",
            "date": today,
            "description": "Published via publish-update.sh --patch",
            "package": pkg
        }
        data = [x for x in data if x.get("id") != entry["id"]]
        data.append(entry)
    json.dump(data, open(path, "w"), indent=2)
    open(path, "a").write("\n")
PY

cd "$REPO_DIR"
git add -A
git commit -m "Publish $MODE update: $*" || true
env -u http_proxy -u https_proxy -u all_proxy -u HTTP_PROXY -u HTTPS_PROXY -u ALL_PROXY git push origin main

echo "Published $MODE update successfully."
