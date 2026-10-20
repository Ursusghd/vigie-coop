<#
Lance l'application desktop VIGIE-Coop en mode développement (Windows).

Étapes :
  1. vérifie les prérequis (scripts\verifier-prerequis.ps1 -Mode desktop),
     sans rien installer ; s'arrête si un prérequis obligatoire manque ;
  2. installe les dépendances JavaScript à l'identique du package-lock.json
     (npm ci, dans desktop\) ;
  3. compile le backend Rust et ouvre la fenêtre (npm run tauri dev).

La première compilation Rust prend de l'ordre de 5 à 15 minutes ; les
suivantes sont incrémentales.

Usage (depuis la racine du dépôt) :
  powershell -ExecutionPolicy Bypass -File scripts\demarrer-desktop.ps1
#>
$ErrorActionPreference = 'Stop'
$Racine = Split-Path -Parent $PSScriptRoot
# Relance la vérification avec le même interpréteur (powershell.exe ou pwsh.exe).
$Interpreteur = (Get-Process -Id $PID).Path

Write-Host '== 1/3 Vérification des prérequis =='
& $Interpreteur -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'verifier-prerequis.ps1') -Mode desktop
if ($LASTEXITCODE -ne 0) {
    Write-Host ''
    Write-Host 'Arrêt : au moins un prérequis obligatoire manque (voir [MANQUANT] ci-dessus).' -ForegroundColor Red
    exit 1
}

Set-Location (Join-Path $Racine 'desktop')

Write-Host ''
Write-Host '== 2/3 Installation des dépendances JavaScript (npm ci) =='
& npm ci
if ($LASTEXITCODE -ne 0) { Write-Host 'Échec de npm ci.' -ForegroundColor Red; exit $LASTEXITCODE }

Write-Host ''
Write-Host '== 3/3 Compilation et lancement (npm run tauri dev) =='
Write-Host "Le chemin du fichier contenant le jeton d'appairage mobile s'affichera"
Write-Host "ci-dessous sous la forme : « API réseau : jeton d'appairage dans ... »."
& npm run tauri dev
exit $LASTEXITCODE
