<#
Lance l'application mobile VIGIE-Coop (PWA) en mode développement (Windows).

Étapes :
  1. vérifie les prérequis (scripts\verifier-prerequis.ps1 -Mode mobile),
     sans rien installer ; s'arrête si un prérequis obligatoire manque ;
  2. installe les dépendances à l'identique du package-lock.json (npm ci) ;
  3. lance le serveur Vite sur http://localhost:1421 (npm run dev),
     accessible aussi depuis un téléphone du même réseau (adresse affichée).

Usage (depuis la racine du dépôt) :
  powershell -ExecutionPolicy Bypass -File scripts\demarrer-mobile.ps1
#>
$ErrorActionPreference = 'Stop'
$Racine = Split-Path -Parent $PSScriptRoot
# Relance la vérification avec le même interpréteur (powershell.exe ou pwsh.exe).
$Interpreteur = (Get-Process -Id $PID).Path

Write-Host '== 1/3 Vérification des prérequis =='
& $Interpreteur -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'verifier-prerequis.ps1') -Mode mobile
if ($LASTEXITCODE -ne 0) {
    Write-Host ''
    Write-Host 'Arrêt : au moins un prérequis obligatoire manque (voir [MANQUANT] ci-dessus).' -ForegroundColor Red
    exit 1
}

Set-Location (Join-Path $Racine 'mobile')

Write-Host ''
Write-Host '== 2/3 Installation des dépendances JavaScript (npm ci) =='
& npm ci
if ($LASTEXITCODE -ne 0) { Write-Host 'Échec de npm ci.' -ForegroundColor Red; exit $LASTEXITCODE }

Write-Host ''
Write-Host '== 3/3 Lancement du serveur mobile (npm run dev) =='
& npm run dev
exit $LASTEXITCODE
