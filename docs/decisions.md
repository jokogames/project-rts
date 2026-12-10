# Décisions

## Un paquet, deux programmes
`red-skirmish` (le jeu Bevy : Windows, Linux, macOS et navigateur) et `red-server` (le serveur de match, sans Bevy) vivent dans le même paquet. Les features `client` et `server` gardent les dépendances de l'un hors de la build de l'autre ; la simulation (`src/sim.rs`) et le protocole (`src/net.rs`) sont partagés.

## Serveur autoritaire, une seule salle
Le serveur fait tourner la seule vraie simulation et envoie l'état complet dix fois par seconde. Les deux premiers connectés jouent, les suivants regardent. Quand tout le monde part, une partie neuve est préparée.

## Le jeu sous /play, l'accueil à la racine
Comme les autres projets jouables dans le navigateur, la racine `/rts/` est une page d'accueil et le jeu est à `/rts/play/` (avant le 2026-12-10 : `/project-rts/`, qui redirige). Le WebSocket suit le jeu (`/rts/play/ws`) parce que le client navigateur le déduit du chemin de sa page.

## Les téléchargements viennent de la release GitHub
La page lit la dernière release (via `/shared/joko.js`, commun à tous les projets) : le serveur n'héberge que le site et le serveur de match.

## Installeurs Velopack, mêmes que Project Racing
Un installeur par système, qui met le jeu à jour au démarrage suivant. Chaque système a son canal (`win-x64`, `linux-x64`, `osx-arm64`) pour que les fichiers des trois builds ne se marchent pas dessus dans la release. macOS n'est pas signé.

## Français ou anglais
Le jeu et les pages suivent le choix FR/EN du site (cookie `locale`), sinon la langue du navigateur ou du système (`src/lang.rs`, `--lang fr|en`).
