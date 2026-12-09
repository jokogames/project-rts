# CI et déploiement

Tout part d'un tag `v*` poussé sur GitHub ; rien ne tourne sur les push de branche. Le tag doit correspondre à la version de `Cargo.toml` (`v0.2.0` pour `version = "0.2.0"`), sinon la CI s'arrête.

## Ce qui est en ligne

| URL | Contenu |
|---|---|
| `https://<hôte>/project-rts/` | page d'accueil : jouer dans le navigateur, télécharger l'exe Windows |
| `https://<hôte>/project-rts/play/` | le jeu en WebAssembly |
| `wss://<hôte>/project-rts/play/ws` | le serveur de match, derrière Apache |

L'exécutable Windows n'est pas hébergé sur le serveur : la page pointe vers `releases/latest/download/red-skirmish.exe`. Il se connecte par défaut à `wss://jokogames.com/project-rts/play/ws` (`src/net.rs`) ; le navigateur, lui, déduit l'adresse de la page.

## Workflow `.github/workflows/ci.yml`

| Job | Machine | Étapes |
|---|---|---|
| **Build** | Windows | vérification du tag, `cargo fmt --check`, clippy sans warning, tests, build release de `red-skirmish.exe` |
| **Build web and server** | Ubuntu | clippy du serveur, `red-server` en Linux statique (musl), module wasm (profil `web`) |
| **Deploy** | Ubuntu | installe wasm-bindgen et wasm-opt (`deploy/tools.sh`), publie la release GitHub du tag (marquée « latest ») avec l'exe, puis lance `deploy/deploy.sh` |

Secrets du dépôt : `DEPLOY_HOST`, `DEPLOY_SSH_KEY` (clé privée sans phrase de passe, dédiée à ce dépôt), `DEPLOY_USER` (facultatif, `root` par défaut). La clé publique correspondante doit figurer dans les `authorized_keys` de cet utilisateur.

## Serveur

`deploy/deploy.sh` assemble une archive (page d'accueil remplie avec la version, la taille et le SHA-256 de l'exe, module wasm passé par wasm-bindgen et wasm-opt, binaire du serveur), l'envoie puis lance `deploy/remote.sh` en root. Ce dernier, idempotent :

- crée l'utilisateur système `red-skirmish` et l'unité systemd du même nom (serveur sur `127.0.0.1:8090`) ;
- remplace `/var/www/html/project-rts` d'un bloc (page d'accueil et `play/`) ;
- écrit `/etc/apache2/red-skirmish.conf` (proxy WebSocket, type MIME du wasm) et l'inclut dans le virtual host 443, après sauvegarde, avec `apache2ctl configtest` avant rechargement et restauration en cas d'échec.

À la fin, `deploy.sh` vérifie que la page d'accueil et `play/` répondent 200 et que `play/ws` est bien relayé.

Pour déployer à la main depuis Git Bash (avec wasm-bindgen à la version de `Cargo.lock`) :

```powershell
bash deploy/deploy.sh --host <hôte> --version 0.2.0 --build
```

## Publier une version

1. Monter `version` dans `Cargo.toml`, commiter, pousser.
2. `git tag v<version>` puis `git push origin v<version>`.
