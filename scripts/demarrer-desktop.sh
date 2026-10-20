#!/usr/bin/env bash
# Lance l'application desktop VIGIE-Coop en mode développement (Linux, macOS).
#
# Étapes :
#   1. vérifie les prérequis (scripts/verifier-prerequis.sh --desktop),
#      sans rien installer ; s'arrête si un prérequis obligatoire manque ;
#   2. installe les dépendances JavaScript à l'identique du package-lock.json
#      (npm ci, dans desktop/) ;
#   3. compile le backend Rust et ouvre la fenêtre (npm run tauri dev).
#
# La première compilation Rust prend de l'ordre de 5 à 15 minutes ; les
# suivantes sont incrémentales (quelques secondes à une minute).
#
# Usage : bash scripts/demarrer-desktop.sh

set -eu

RACINE="$(cd "$(dirname "$0")/.." && pwd)"

echo "== 1/3 Vérification des prérequis =="
if ! bash "$RACINE/scripts/verifier-prerequis.sh" --desktop; then
  echo
  echo "Arrêt : au moins un prérequis obligatoire manque (voir [MANQUANT] ci-dessus)." >&2
  exit 1
fi

cd "$RACINE/desktop"

echo
echo "== 2/3 Installation des dépendances JavaScript (npm ci) =="
npm ci

echo
echo "== 3/3 Compilation et lancement (npm run tauri dev) =="
echo "Le chemin du fichier contenant le jeton d'appairage mobile s'affichera"
echo "ci-dessous sous la forme : « API réseau : jeton d'appairage dans ... »."
exec npm run tauri dev
