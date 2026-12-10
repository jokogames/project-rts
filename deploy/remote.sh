#!/bin/sh
# Runs as root on the server, from the unpacked deploy archive (deploy/deploy.sh calls it).
# Idempotent: the first run sets the machine up, later runs only swap the binary and web files.
#
#   user + home            /home/red-skirmish
#   match server           /home/red-skirmish/red-server, systemd unit red-skirmish, 127.0.0.1:$PORT
#   landing page           /var/www/html/rts/index.html
#   browser game           /var/www/html/rts/play/
#   Apache                 /etc/apache2/red-skirmish.conf, Included in the :443 virtual host,
#                          carries wss://<site>/rts/play/ws to the match server
#   old address            /project-rts/... redirects (301) to /rts/...; its WebSocket still
#                          reaches the match server, for the builds made before the move. The
#                          empty /var/www/html/project-rts stays, so the site's Rails app (which
#                          takes every path without a folder there) leaves it to Apache.
#
# The virtual host is backed up first; Apache's config is tested before reload and restored if the
# test fails, so a mistake here can't take down the rest of the site.
set -eu

NAME=red-skirmish
PORT=${PORT:-8090}
HOME_DIR=/home/$NAME
WEB_DIR=/var/www/html/rts
URL_PATH=/rts
OLD_DIR=/var/www/html/project-rts
OLD_PATH=/project-rts
UNIT=/etc/systemd/system/$NAME.service
CONF=/etc/apache2/$NAME.conf
VHOST=${VHOST:-$(readlink -f /etc/apache2/sites-enabled/000-default-le-ssl.conf)}

say() { echo "==> $1"; }

id "$NAME" >/dev/null 2>&1 || { say "creating user $NAME"; useradd --system --create-home --home-dir "$HOME_DIR" --shell /usr/sbin/nologin "$NAME"; }

unit_text="[Unit]
Description=Red Skirmish match server
After=network.target

[Service]
User=$NAME
Group=$NAME
WorkingDirectory=$HOME_DIR
ExecStart=$HOME_DIR/red-server --host 127.0.0.1 --port $PORT
Restart=on-failure
RestartSec=2
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=read-only

[Install]
WantedBy=multi-user.target
"
if [ ! -f "$UNIT" ] || [ "$(cat "$UNIT")" != "$(printf '%s' "$unit_text")" ]; then
    say "writing $UNIT"
    printf '%s' "$unit_text" > "$UNIT"
    systemctl daemon-reload
    systemctl enable "$NAME.service"
fi

say "installing the match server"
install -o "$NAME" -g "$NAME" -m 755 red-server "$HOME_DIR/red-server.new"
mv -f "$HOME_DIR/red-server.new" "$HOME_DIR/red-server"
systemctl restart "$NAME.service"

say "installing the site"
rm -rf "$WEB_DIR.new" "$WEB_DIR.old"
cp -r site "$WEB_DIR.new"
chown -R root:root "$WEB_DIR.new"
chmod -R a+rX "$WEB_DIR.new"
[ -d "$WEB_DIR" ] && mv "$WEB_DIR" "$WEB_DIR.old"
mv "$WEB_DIR.new" "$WEB_DIR"
rm -rf "$WEB_DIR.old"
rm -rf "$OLD_DIR"
mkdir -p "$OLD_DIR"

conf_text="# Red Skirmish at $URL_PATH/: site from $WEB_DIR, match server WebSocket at $URL_PATH/play/ws.
ProxyPass $URL_PATH/play/ws http://127.0.0.1:$PORT/ws upgrade=websocket
# Old address: the pages move, the WebSocket of older builds still works.
ProxyPass $OLD_PATH/play/ws http://127.0.0.1:$PORT/ws upgrade=websocket
RedirectMatch permanent \"^$OLD_PATH(?!/play/ws)(/.*)?\$\" \"$URL_PATH\$1\"
<Directory \"$WEB_DIR\">
	Options -Indexes
	AllowOverride None
	Require all granted
	AddType application/wasm .wasm
</Directory>
"
reload=false
if [ ! -f "$CONF" ] || [ "$(cat "$CONF")" != "$(printf '%s' "$conf_text")" ]; then
    say "writing $CONF"
    printf '%s' "$conf_text" > "$CONF"
    reload=true
fi
for module in proxy proxy_http; do
    if [ ! -e "/etc/apache2/mods-enabled/$module.load" ]; then
        say "enabling Apache module $module"
        a2enmod -q "$module"
        reload=true
    fi
done
backup=
if ! grep -qF "Include $CONF" "$VHOST"; then
    backup="$VHOST.before-$NAME.$(date +%Y%m%d-%H%M%S)"
    say "adding Include to $VHOST (backup: $backup)"
    cp -p "$VHOST" "$backup"
    sed -i "\|</VirtualHost>|i Include $CONF" "$VHOST"
    reload=true
fi
if $reload; then
    if out=$(apache2ctl configtest 2>&1); then
        systemctl reload apache2
        say "Apache reloaded"
    else
        [ -n "$backup" ] && cp -p "$backup" "$VHOST"
        echo "$out" >&2
        echo "error: Apache refused the configuration; virtual host restored" >&2
        exit 1
    fi
fi

sleep 2
systemctl is-active --quiet "$NAME.service" || {
    journalctl -u "$NAME.service" -n 30 --no-pager >&2
    echo "error: $NAME.service is not running" >&2
    exit 1
}
say "done"
