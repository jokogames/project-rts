# Décisions

## Un paquet, deux programmes
`red-skirmish` (le jeu Bevy, Windows et navigateur) et `red-server` (le serveur de match Linux, sans Bevy) vivent dans le même paquet. Les features `client` et `server` gardent les dépendances de l'un hors de la build de l'autre ; la simulation (`src/sim.rs`) et le protocole (`src/net.rs`) sont partagés.

## Serveur autoritaire, une seule salle
Le serveur fait tourner la seule vraie simulation et envoie l'état complet dix fois par seconde. Les deux premiers connectés jouent, les suivants regardent. Quand tout le monde part, une partie neuve est préparée.

## Le jeu sous /play, l'accueil à la racine
Comme les autres projets jouables dans le navigateur, la racine `/project-rts/` est une page d'accueil et le jeu est à `/project-rts/play/`. Le WebSocket suit le jeu (`/project-rts/play/ws`) parce que le client navigateur le déduit du chemin de sa page.

## L'exe vient de la release GitHub
Le bouton de téléchargement pointe vers `releases/latest/download/red-skirmish.exe` : le serveur n'héberge que le site et le serveur de match.
