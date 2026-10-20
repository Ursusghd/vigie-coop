#!/usr/bin/env bash
# Lance l'application mobile VIGIE-Coop (PWA) en mode développement (Linux, macOS).
#
# Étapes :
#   1. vérifie les prérequis (scripts/verifier-prerequis.sh --mobile),
#      sans rien installer ; s'arrête si un prérequis obligatoire manque ;
#   2. installe les dépendances à l'identique du package-lock.json (npm ci) ;
#   3. lance le serveur Vite sur http://localhost:1421 (npm run dev),
#      accessible aussi depuis un téléphone du même réseau (adresse affichée).
#
# Usage : bash scripts/demarrer-mobile.sh

set -eu

RACINE="$(cd "$(dirname "$0")/.." && pwd)"

echo "== 1/3 Vérification des prérequis =="
if ! bash "$RACINE/scripts/verifier-prerequis.sh" --mobile; then
  echo
  echo "Arrêt : au moins un prérequis obligatoire manque (voir [MANQUANT] ci-dessus)." >&2
  exit 1
fi

cd "$RACINE/mobile"

echo
echo "== 2/3 Installation des dépendances JavaScript (npm ci) =="
npm ci

echo
echo "== 3/3 Lancement du serveur mobile (npm run dev) =="
exec npm run dev
