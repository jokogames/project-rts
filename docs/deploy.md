# CI et déploiement

Tout part d'un tag `v*` poussé sur GitHub ; rien ne tourne sur les push de branche. Le tag doit correspondre à la version de `Cargo.toml` (`v0.2.0` pour `version = "0.2.0"`), sinon la CI s'arrête.

## Ce qui est en ligne

| URL | Contenu |
|---|---|
| `https://<hôte>/rts/` | page d'accueil FR/EN : jouer dans le navigateur, téléchargements de la dernière release |
| `https://<hôte>/rts/play/` | le jeu en WebAssembly |
| `wss://<hôte>/rts/play/ws` | le serveur de match, derrière Apache |
| `https://<hôte>/project-rts/...` | ancienne adresse : redirection 301 vers `/rts/...` ; son `play/ws` reste relayé pour les builds d'avant |

La page charge `/shared/joko.js` du site jokogames.com (dépôt jokogames-com) : langue (cookie `locale` du site, puis langue du navigateur) et tableau des téléchargements lu dans la dernière release GitHub. Les fichiers de la release portent les noms communs à tous les projets Joko Games :

| Fichier | Quoi |
|---|---|
| `red-skirmish-windows-x64-setup.exe`, `red-skirmish-linux-x64.AppImage`, `red-skirmish-macos-arm64-setup.pkg` | installeurs Velopack, le jeu se met à jour tout seul (`src/update.rs`) |
| `red-skirmish-windows-x64.exe`, `red-skirmish-linux-x64.tar.gz`, `red-skirmish-macos-arm64.tar.gz` | le jeu seul, sans mise à jour |
| `red-server-windows-x64.exe`, `red-server-linux-x64` (statique), `red-server-macos-arm64` | le serveur de match |
| `releases.<canal>.json`, `*.nupkg`, `assets.<canal>.json` | flux de mise à jour Velopack (canaux `win-x64`, `linux-x64`, `osx-arm64`) |

Le jeu natif se connecte par défaut à `wss://jokogames.com/rts/play/ws` (`src/net.rs`) ; le navigateur déduit l'adresse de la page.

## Workflow `.github/workflows/ci.yml`

Mêmes jobs dans tous les projets : **Check** → **Build Windows / Linux / macOS / web** → **Release** → **Deploy**.

| Job | Machine | Étapes |
|---|---|---|
| **Check** | Ubuntu | tag = version de `Cargo.toml`, `cargo fmt --check`, clippy (jeu, serveur, navigateur), tests |
| **Build Windows / Linux / macOS** | runner du système | jeu + serveur en release, installeur `vpk pack`, noms communs (`deploy/collect.sh`) |
| **Build web** | Ubuntu | module wasm (profil `web`) |
| **Release** | Ubuntu | release GitHub du tag marquée « latest » ; relançable (fichiers remplacés) ; part sans macOS si aucun runner macOS ne vient |
| **Deploy** | Ubuntu | `deploy/deploy.sh` : page, jeu navigateur, serveur de match |

« Run workflow » (workflow_dispatch) fait tout sauf Release et Deploy : un essai à blanc. Un push sans tag ne lance rien.

Secrets du dépôt : `DEPLOY_HOST`, `DEPLOY_SSH_KEY` (clé privée sans phrase de passe, dédiée à ce dépôt), `DEPLOY_USER` (facultatif, `root` par défaut). La clé publique doit être dans `/root/.ssh/instance_keys` (Scaleway régénère `authorized_keys` au démarrage) : `deploy/setup-ci.sh` s'en charge.

## Serveur

`deploy/deploy.sh` assemble une archive (page d'accueil remplie avec la version, module wasm passé par wasm-bindgen et wasm-opt, binaire du serveur), l'envoie puis lance `deploy/remote.sh` en root. Ce dernier, idempotent :

- crée l'utilisateur système `red-skirmish` et l'unité systemd du même nom (serveur sur `127.0.0.1:8090`) ;
- remplace `/var/www/html/rts` d'un bloc (page d'accueil et `play/`) et laisse `/var/www/html/project-rts` vide, pour que l'app Rails du site laisse Apache rediriger l'ancienne adresse ;
- écrit `/etc/apache2/red-skirmish.conf` (proxy WebSocket nouveau et ancien chemin, redirection 301 de `/project-rts`, type MIME du wasm) et l'inclut dans le virtual host 443, après sauvegarde, avec `apache2ctl configtest` avant rechargement et restauration en cas d'échec.

À la fin, `deploy.sh` vérifie que la page d'accueil et `play/` répondent 200 et que `play/ws` est bien relayé, et que l'ancienne adresse redirige.

Pour déployer à la main depuis Git Bash (avec wasm-bindgen à la version de `Cargo.lock`) :

```powershell
bash deploy/deploy.sh --host <hôte> --version 0.2.0 --build
```

## Publier une version

1. Monter `version` dans `Cargo.toml`, commiter, pousser.
2. `git tag v<version>` puis `git push origin v<version>`.
