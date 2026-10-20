#!/usr/bin/env bash
# Vérification des prérequis de VIGIE-Coop (Linux et macOS).
#
# Ce script NE MODIFIE RIEN et N'INSTALLE RIEN : il constate, puis affiche
# pour chaque élément manquant la commande d'installation suggérée, à lancer
# soi-même si on le souhaite.
#
# Usage :
#   bash scripts/verifier-prerequis.sh            # desktop + mobile + assistant
#   bash scripts/verifier-prerequis.sh --desktop  # uniquement ce qu'il faut au desktop
#   bash scripts/verifier-prerequis.sh --mobile   # uniquement ce qu'il faut au mobile
#
# Code de sortie : 0 si tous les prérequis OBLIGATOIRES sont présents,
# 1 sinon. Les éléments optionnels (Ollama, modèles, port 4737...) ne
# produisent qu'un avertissement.
#
# Compatible bash 3.2 (macOS) : pas de tableaux associatifs ni de ${var,,}.

set -u

# --------------------------------------------------------------------------
# Paramètres
# --------------------------------------------------------------------------
MODE="tout"
case "${1:-}" in
  --desktop) MODE="desktop" ;;
  --mobile)  MODE="mobile" ;;
  ""|--tout) MODE="tout" ;;
  -h|--help)
    sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
    exit 0 ;;
  *)
    echo "Option inconnue : $1 (attendu : --desktop, --mobile ou rien)" >&2
    exit 2 ;;
esac

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
CONFIG_ASSISTANT="$RACINE/config/assistant.yaml"

PORT_DESKTOP=1420     # desktop/vite.config.ts (strictPort: true)
PORT_HMR=1421         # desktop/vite.config.ts (HMR, seulement si TAURI_DEV_HOST est défini)
PORT_MOBILE=1421      # mobile/package.json et mobile/vite.config.ts
PORT_API=4737         # desktop/src-tauri/src/api.rs (API réseau locale)
RUST_MIN="1.77.2"     # version minimale de Rust exigée par Tauri 2

# --------------------------------------------------------------------------
# Affichage
# --------------------------------------------------------------------------
if [ -t 1 ]; then
  VERT=$'\033[32m'; ROUGE=$'\033[31m'; JAUNE=$'\033[33m'; GRAS=$'\033[1m'; RAZ=$'\033[0m'
else
  VERT=""; ROUGE=""; JAUNE=""; GRAS=""; RAZ=""
fi

NB_OK=0
NB_MANQUANT=0
NB_ATTENTION=0
RECAP=""

ajouter_recap() { RECAP="${RECAP}$1"$'\n'; }

ok() {
  NB_OK=$((NB_OK + 1))
  printf '  %s[OK]%s        %s\n' "$VERT" "$RAZ" "$1"
  ajouter_recap "  [OK]        $1"
}

# manquant "libellé" "commande suggérée"
manquant() {
  NB_MANQUANT=$((NB_MANQUANT + 1))
  printf '  %s[MANQUANT]%s  %s\n' "$ROUGE" "$RAZ" "$1"
  [ -n "${2:-}" ] && printf '              -> à installer : %s\n' "$2"
  ajouter_recap "  [MANQUANT]  $1"
}

# attention "libellé" "commande suggérée"   (optionnel : n'échoue pas)
attention() {
  NB_ATTENTION=$((NB_ATTENTION + 1))
  printf '  %s[ATTENTION]%s %s\n' "$JAUNE" "$RAZ" "$1"
  [ -n "${2:-}" ] && printf '              -> suggestion : %s\n' "$2"
  ajouter_recap "  [ATTENTION] $1"
}

titre() { printf '\n%s%s%s\n' "$GRAS" "$1" "$RAZ"; }

existe() { command -v "$1" >/dev/null 2>&1; }

# version_ge A B : vrai si A >= B (comparaison numérique champ par champ)
version_ge() {
  local a b i va vb
  a="$1"; b="$2"
  for i in 1 2 3; do
    va="$(echo "$a" | cut -d. -f"$i")"; va="${va%%[!0-9]*}"; va="${va:-0}"
    vb="$(echo "$b" | cut -d. -f"$i")"; vb="${vb%%[!0-9]*}"; vb="${vb:-0}"
    if [ "$va" -gt "$vb" ]; then return 0; fi
    if [ "$va" -lt "$vb" ]; then return 1; fi
  done
  return 0
}

# --------------------------------------------------------------------------
# Système
# --------------------------------------------------------------------------
OS="$(uname -s)"
DISTRIB="inconnue"
GESTIONNAIRE=""
if [ "$OS" = "Linux" ] && [ -r /etc/os-release ]; then
  # shellcheck disable=SC1091
  DISTRIB="$(. /etc/os-release; echo "${ID:-inconnue} ${ID_LIKE:-}")"
  case "$DISTRIB" in
    *debian*|*ubuntu*) GESTIONNAIRE="apt" ;;
    *fedora*|*rhel*)   GESTIONNAIRE="dnf" ;;
    *arch*)            GESTIONNAIRE="pacman" ;;
    *suse*)            GESTIONNAIRE="zypper" ;;
  esac
fi

suggestion_nodejs() {
  case "$OS" in
    Darwin) echo "brew install node@22   (ou https://nodejs.org, version LTS 22)" ;;
    *)      echo "nvm install 22   (nvm : https://github.com/nvm-sh/nvm), ou https://nodejs.org ; éviter le paquet apt nodejs, souvent trop ancien" ;;
  esac
}

SUGG_RUST="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   puis rouvrir le terminal"

printf '%sVérification des prérequis VIGIE-Coop%s (mode : %s, système : %s)\n' "$GRAS" "$RAZ" "$MODE" "$OS"
echo "Aucune installation n'est effectuée par ce script."

# --------------------------------------------------------------------------
# 1. Node.js et npm
# --------------------------------------------------------------------------
titre "1. Node.js et npm"
if existe node; then
  NODE_V="$(node -v 2>/dev/null | sed 's/^v//')"
  NODE_MAJ="$(echo "$NODE_V" | cut -d. -f1)"
  NODE_MIN="$(echo "$NODE_V" | cut -d. -f2)"
  # Desktop (Vite 8) : ^20.19.0 || >=22.12.0
  NODE_DESKTOP_OK=0
  if [ "$NODE_MAJ" -eq 20 ] && [ "$NODE_MIN" -ge 19 ]; then NODE_DESKTOP_OK=1; fi
  if [ "$NODE_MAJ" -eq 22 ] && [ "$NODE_MIN" -ge 12 ]; then NODE_DESKTOP_OK=1; fi
  if [ "$NODE_MAJ" -ge 23 ]; then NODE_DESKTOP_OK=1; fi
  # Mobile (Vite 5) : ^18.0.0 || >=20.0.0
  NODE_MOBILE_OK=0
  if [ "$NODE_MAJ" -eq 18 ] || [ "$NODE_MAJ" -ge 20 ]; then NODE_MOBILE_OK=1; fi

  if [ "$MODE" = "mobile" ]; then
    if [ "$NODE_MOBILE_OK" -eq 1 ]; then ok "Node.js $NODE_V (mobile : 18+ ou 20+ requis)"
    else manquant "Node.js $NODE_V trop ancien pour le mobile (18+ ou 20+ requis)" "$(suggestion_nodejs)"; fi
  else
    if [ "$NODE_DESKTOP_OK" -eq 1 ]; then ok "Node.js $NODE_V (desktop : 20.19+ ou 22.12+ requis)"
    else manquant "Node.js $NODE_V incompatible avec Vite 8 du desktop (20.19+ ou 22.12+ requis ; 21.x refusé)" "$(suggestion_nodejs)"; fi
  fi
else
  manquant "Node.js introuvable" "$(suggestion_nodejs)"
fi

if existe npm; then
  ok "npm $(npm -v 2>/dev/null)"
else
  manquant "npm introuvable (normalement fourni avec Node.js)" "$(suggestion_nodejs)"
fi

# --------------------------------------------------------------------------
# 2. Rust (desktop uniquement)
# --------------------------------------------------------------------------
if [ "$MODE" != "mobile" ]; then
  titre "2. Rust (backend Tauri)"
  if existe rustc && existe cargo; then
    RUSTC_V="$(rustc --version 2>/dev/null | awk '{print $2}')"
    if version_ge "$RUSTC_V" "$RUST_MIN"; then
      ok "rustc $RUSTC_V, $(cargo --version 2>/dev/null)"
    else
      manquant "rustc $RUSTC_V trop ancien (Tauri 2 exige $RUST_MIN+)" "rustup update stable"
    fi
    case "$RUSTC_V" in
      *nightly*|*beta*) attention "toolchain Rust non stable ($RUSTC_V)" "rustup default stable" ;;
    esac
    if existe rustup; then
      CHAINE="$(rustup show active-toolchain 2>/dev/null | head -n1)"
      case "$CHAINE" in
        stable*) ok "toolchain active : $CHAINE" ;;
        "")      attention "rustup ne signale aucune toolchain active" "rustup default stable" ;;
        *)       attention "toolchain active non stable : $CHAINE" "rustup default stable" ;;
      esac
    else
      attention "rustup absent (Rust installé autrement) : impossible de confirmer la toolchain stable" "$SUGG_RUST"
    fi
  else
    manquant "rustc/cargo introuvables" "$SUGG_RUST"
  fi
fi

# --------------------------------------------------------------------------
# 3. Bibliothèques système Tauri 2 (desktop uniquement)
# --------------------------------------------------------------------------
if [ "$MODE" != "mobile" ]; then
  titre "3. Dépendances système de Tauri 2"
  if [ "$OS" = "Linux" ]; then
    case "$GESTIONNAIRE" in
      apt)    SUGG_LIBS="sudo apt update && sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev pkg-config" ;;
      dnf)    SUGG_LIBS="sudo dnf install -y webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel pkgconf-pkg-config && sudo dnf group install -y c-development" ;;
      pacman) SUGG_LIBS="sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool pkgconf" ;;
      zypper) SUGG_LIBS="sudo zypper in webkit2gtk3-devel libopenssl-devel curl wget file libappindicator3-1 librsvg-devel pkg-config && sudo zypper in -t pattern devel_basis" ;;
      *)      SUGG_LIBS="voir https://v2.tauri.app/start/prerequisites/#linux (distribution non reconnue : $DISTRIB)" ;;
    esac

    if existe cc || existe gcc; then ok "compilateur C (cc/gcc)"
    else manquant "compilateur C introuvable (build-essential)" "$SUGG_LIBS"; fi

    if existe pkg-config; then
      ok "pkg-config"
      for LIB in webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0 gtk+-3.0; do
        if pkg-config --exists "$LIB" 2>/dev/null; then
          ok "$LIB $(pkg-config --modversion "$LIB" 2>/dev/null)"
        else
          manquant "bibliothèque de développement $LIB" "$SUGG_LIBS"
        fi
      done
      if pkg-config --exists librsvg-2.0 2>/dev/null; then ok "librsvg-2.0"
      else attention "librsvg-2.0 absente (recommandée par Tauri)" "$SUGG_LIBS"; fi
    else
      manquant "pkg-config introuvable (impossible de vérifier webkit2gtk-4.1 et consorts)" "$SUGG_LIBS"
    fi

    # libxdo n'a pas de fichier pkg-config : on cherche l'en-tête ou la bibliothèque.
    if [ -f /usr/include/xdo.h ] || (existe ldconfig && ldconfig -p 2>/dev/null | grep -q 'libxdo\.so'); then
      ok "libxdo"
    else
      attention "libxdo non détectée (utilisée par les menus Tauri sous Linux ; détection approximative)" "$SUGG_LIBS"
    fi
  elif [ "$OS" = "Darwin" ]; then
    if xcode-select -p >/dev/null 2>&1; then ok "outils en ligne de commande Xcode ($(xcode-select -p))"
    else manquant "outils en ligne de commande Xcode" "xcode-select --install"; fi
    attention "macOS : non testé par l'équipe, la cible principale reste Windows et Linux" ""
  else
    attention "système $OS non pris en charge par ce script (sous Windows, utiliser scripts/verifier-prerequis.ps1)" ""
  fi
fi

# --------------------------------------------------------------------------
# 4. Ports réseau
# --------------------------------------------------------------------------
titre "4. Ports réseau"

# Affiche le processus qui écoute sur le port (ou rien). Retour 0 si occupé.
port_occupe() {
  local port="$1" sortie=""
  if existe ss; then
    sortie="$(ss -tlnp "sport = :$port" 2>/dev/null | tail -n +2)"
    [ -n "$sortie" ] && { echo "$sortie" | head -n1; return 0; }
    return 1
  fi
  if existe lsof; then
    sortie="$(lsof -nP -iTCP:"$port" -sTCP:LISTEN 2>/dev/null | sed -n 2p)"
    [ -n "$sortie" ] && { echo "$sortie"; return 0; }
    return 1
  fi
  # Dernier recours : tentative de connexion locale.
  if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    echo "(processus non identifiable : ni ss ni lsof)"
    return 0
  fi
  return 1
}

SUGG_PORT_LINUX="identifier le processus : ss -tlnp 'sport = :PORT' (ou lsof -i :PORT), puis l'arrêter (kill <PID>)"

verifier_port() {
  # verifier_port PORT "usage" obligatoire(1|0)
  local port="$1" usage="$2" obligatoire="$3" qui
  if qui="$(port_occupe "$port")"; then
    local sugg="${SUGG_PORT_LINUX//PORT/$port}"
    if [ "$obligatoire" = "1" ]; then
      manquant "port $port occupé ($usage) : $qui" "$sugg"
    else
      attention "port $port occupé ($usage) : $qui" "$sugg"
    fi
  else
    ok "port $port libre ($usage)"
  fi
}

if [ "$MODE" != "mobile" ]; then
  verifier_port "$PORT_DESKTOP" "serveur Vite du desktop, strictPort" 1
  if [ -n "${TAURI_DEV_HOST:-}" ]; then
    verifier_port "$PORT_HMR" "HMR du desktop car TAURI_DEV_HOST=$TAURI_DEV_HOST" 1
    attention "TAURI_DEV_HOST est défini : le HMR du desktop prend le port 1421, le même que le serveur mobile (desktop/vite.config.ts, mobile/vite.config.ts) ; ne pas lancer les deux en même temps" "unset TAURI_DEV_HOST"
  fi
  verifier_port "$PORT_API" "API réseau du desktop pour le mobile ; si occupé, l'app démarre sans API" 0
fi
if [ "$MODE" != "desktop" ]; then
  verifier_port "$PORT_MOBILE" "serveur Vite du mobile ; si occupé, Vite prendra le port suivant" 0
fi

# --------------------------------------------------------------------------
# 5. Assistant IA (optionnel)
# --------------------------------------------------------------------------
if [ "$MODE" != "mobile" ]; then
  titre "5. Assistant IA local (optionnel)"
  MODELE=""; MODELE_REPLI=""; URL_OLLAMA="http://localhost:11434"
  if [ -r "$CONFIG_ASSISTANT" ]; then
    MODELE="$(sed -n 's/^model:[[:space:]]*"\{0,1\}\([^"#]*\)"\{0,1\}.*$/\1/p' "$CONFIG_ASSISTANT" | head -n1 | tr -d ' ')"
    MODELE_REPLI="$(sed -n 's/^fallback_model:[[:space:]]*"\{0,1\}\([^"#]*\)"\{0,1\}.*$/\1/p' "$CONFIG_ASSISTANT" | head -n1 | tr -d ' ')"
    U="$(sed -n 's/^ollama_url:[[:space:]]*"\{0,1\}\([^"#]*\)"\{0,1\}.*$/\1/p' "$CONFIG_ASSISTANT" | head -n1 | tr -d ' ')"
    [ -n "$U" ] && URL_OLLAMA="$U"
  else
    attention "config/assistant.yaml introuvable" ""
  fi

  if existe ollama; then
    ok "ollama présent ($(ollama --version 2>/dev/null | head -n1))"
    LISTE=""
    if existe curl && curl -fsS --max-time 3 "$URL_OLLAMA/api/tags" >/dev/null 2>&1; then
      ok "API Ollama joignable sur $URL_OLLAMA"
      LISTE="$(curl -fsS --max-time 3 "$URL_OLLAMA/api/tags" 2>/dev/null)"
    else
      attention "API Ollama injoignable sur $URL_OLLAMA (service arrêté ?)" "ollama serve   (ou démarrer l'application Ollama)"
      LISTE="$(ollama list 2>/dev/null)"
    fi
    for M in $MODELE $MODELE_REPLI; do
      if echo "$LISTE" | grep -q "$M"; then ok "modèle $M"
      else attention "modèle $M non téléchargé (environ 3 Go)" "ollama pull $M"; fi
    done
  else
    case "$OS" in
      Darwin) SUGG_OLLAMA="brew install ollama   (ou https://ollama.com/download)" ;;
      *)      SUGG_OLLAMA="curl -fsSL https://ollama.com/install.sh | sh   (voir https://ollama.com/download)" ;;
    esac
    attention "Ollama absent : l'application fonctionne, seul l'écran Assistant est désactivé" "$SUGG_OLLAMA"
  fi
fi

# --------------------------------------------------------------------------
# 6. Espace disque (indicatif)
# --------------------------------------------------------------------------
if [ "$MODE" != "mobile" ] && existe df; then
  titre "6. Espace disque (indicatif)"
  LIBRE_KO="$(df -Pk "$RACINE" 2>/dev/null | awk 'NR==2 {print $4}')"
  if [ -n "$LIBRE_KO" ]; then
    LIBRE_GO=$((LIBRE_KO / 1024 / 1024))
    if [ "$LIBRE_GO" -ge 8 ]; then ok "$LIBRE_GO Go libres (8 Go conseillés pour la compilation)"
    else attention "$LIBRE_GO Go libres seulement (8 Go conseillés : target/debug pèse environ 7,5 Go)" "libérer de l'espace disque"; fi
  fi
fi

# --------------------------------------------------------------------------
# Récapitulatif
# --------------------------------------------------------------------------
titre "Récapitulatif"
printf '%s' "$RECAP"
echo
printf '%d OK, %d manquant(s) obligatoire(s), %d avertissement(s) optionnel(s).\n' \
  "$NB_OK" "$NB_MANQUANT" "$NB_ATTENTION"

if [ "$NB_MANQUANT" -gt 0 ]; then
  printf '%sPrérequis obligatoires manquants : installer les éléments [MANQUANT] ci-dessus puis relancer ce script.%s\n' "$ROUGE" "$RAZ"
  exit 1
fi
printf '%sTous les prérequis obligatoires sont présents.%s\n' "$VERT" "$RAZ"
exit 0
