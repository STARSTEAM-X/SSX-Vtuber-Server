#!/bin/bash
# Sets up Debian 12: the server behind Caddy, which does TLS. Needs ssx-vtuber-server (Linux) beside it.
# Usage: sudo bash google-cloud.sh <hostname>...   Run again to update or to change the hostnames; the password stays.
set -euo pipefail
[ $# -gt 0 ] || { echo "Which hostname?"; exit 1; }
hosts="$*"; here="$(cd "$(dirname "$0")" && pwd)"
export DEBIAN_FRONTEND=noninteractive

apt-get update -q
apt-get install -y -q ca-certificates curl gnupg
curl -1sLf https://dl.cloudsmith.io/public/caddy/stable/gpg.key | gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
curl -1sLf https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt -o /etc/apt/sources.list.d/caddy-stable.list
chmod 644 /usr/share/keyrings/caddy-stable-archive-keyring.gpg /etc/apt/sources.list.d/caddy-stable.list
apt-get update -q
apt-get install -y -q caddy

install -m 755 "$here/ssx-vtuber-server" /usr/local/bin/ssx-vtuber-server
install -d -m 700 /etc/ssx-vtuber
if [ ! -s /etc/ssx-vtuber/password ]; then
  (umask 077; head -c 24 /dev/urandom | base64 | tr -d '\n' > /etc/ssx-vtuber/password)
fi

cat > /usr/local/bin/ssx-vtuber-start <<'X'
#!/bin/sh
CREATE_PASSWORD="$(cat "$CREDENTIALS_DIRECTORY/password")"
export CREATE_PASSWORD
exec /usr/local/bin/ssx-vtuber-server
X
cat > /usr/local/sbin/ssx-password <<'X'
#!/bin/bash
set -euo pipefail
read -rsp "New room password: " a; echo
read -rsp "Again: " b; echo
[ -n "$a" ] && [ "$a" = "$b" ] || { echo "Empty or not the same. Nothing changed."; exit 1; }
umask 077
printf %s "$a" > /etc/ssx-vtuber/password
systemctl restart ssx-vtuber
echo "Changed."
X
chmod 755 /usr/local/bin/ssx-vtuber-start /usr/local/sbin/ssx-password

cat > /etc/systemd/system/ssx-vtuber.service <<'X'
[Unit]
Description=SSX VTuber Server
After=network-online.target
Wants=network-online.target

[Service]
# 200 GB a month out are free in the Standard Tier. This stays below them.
ExecStart=/usr/local/bin/ssx-vtuber-start
LoadCredential=password:/etc/ssx-vtuber/password
Environment=PORT=8080 MOST_GB=180 USAGE_FILE=/var/lib/ssx-vtuber/usage
DynamicUser=yes
StateDirectory=ssx-vtuber
ProtectHome=yes
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
X

cat > /etc/caddy/Caddyfile <<X
${hosts// /, } {
	reverse_proxy 127.0.0.1:8080
}
X
systemctl daemon-reload
systemctl enable -q ssx-vtuber caddy
systemctl restart ssx-vtuber caddy
sleep 2
systemctl is-active ssx-vtuber caddy
