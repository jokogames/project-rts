#!/usr/bin/env bash
# One-time (or rotation) setup of the CI deploy key for Red Skirmish.
# Creates ~/.ssh/project-rts-ci, authorizes it on root@jokogames.com (also in
# /root/.ssh/instance_keys, which Scaleway's scw-fetch-ssh-keys keeps at boot),
# and stores the private key in the repository's DEPLOY_SSH_KEY secret.
set -euo pipefail
HOST=${1:-jokogames.com}
KEY="$HOME/.ssh/project-rts-ci"
REPO=jokogames/project-rts

[ -f "$KEY" ] || ssh-keygen -q -t ed25519 -N "" -C project-rts-ci -f "$KEY"
pub=$(cat "$KEY.pub")
ssh "root@$HOST" "touch /root/.ssh/instance_keys /root/.ssh/authorized_keys \
    && (grep -qxF '$pub' /root/.ssh/instance_keys || echo '$pub' >> /root/.ssh/instance_keys) \
    && (grep -qxF '$pub' /root/.ssh/authorized_keys || echo '$pub' >> /root/.ssh/authorized_keys)"
gh secret set DEPLOY_SSH_KEY --repo "$REPO" < "$KEY"
gh secret set DEPLOY_HOST --repo "$REPO" --body "$HOST"
ssh -o BatchMode=yes -i "$KEY" "root@$HOST" true && echo "CI key OK"
