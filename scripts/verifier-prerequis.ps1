<#
Vérification des prérequis de VIGIE-Coop (Windows, PowerShell 5.1 ou 7).

Ce script NE MODIFIE RIEN et N'INSTALLE RIEN : il constate, puis affiche
pour chaque élément manquant la commande d'installation suggérée, à lancer
soi-même si on le souhaite.

Usage (depuis la racine du dépôt) :
  powershell -ExecutionPolicy Bypass -File scripts\verifier-prerequis.ps1            # tout
  powershell -ExecutionPolicy Bypass -File scripts\verifier-prerequis.ps1 -Mode desktop
  powershell -ExecutionPolicy Bypass -File scripts\verifier-prerequis.ps1 -Mode mobile

Code de sortie : 0 si tous les prérequis OBLIGATOIRES sont présents, 1 sinon.
Les éléments optionnels (Ollama, modèles, port 4737...) ne produisent qu'un
avertissement.
#>
param(
    [ValidateSet('tout', 'desktop', 'mobile')]
    [string]$Mode = 'tout'
)

$ErrorActionPreference = 'Continue'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$Racine = Split-Path -Parent $PSScriptRoot
$ConfigAssistant = Join-Path $Racine 'config\assistant.yaml'

$PortDesktop = 1420   # desktop/vite.config.ts (strictPort: true)
$PortHmr     = 1421   # desktop/vite.config.ts (HMR, seulement si TAURI_DEV_HOST est défini)
$PortMobile  = 1421   # mobile/package.json et mobile/vite.config.ts
$PortApi     = 4737   # desktop/src-tauri/src/api.rs (API réseau locale)
$RustMin     = [version]'1.77.2'

$script:NbOk = 0
$script:NbManquant = 0
$script:NbAttention = 0
$script:Recap = New-Object System.Collections.Generic.List[string]

function Ok([string]$Libelle) {
    $script:NbOk++
    Write-Host '  [OK]        ' -ForegroundColor Green -NoNewline
    Write-Host $Libelle
    $script:Recap.Add("  [OK]        $Libelle")
}

function Manquant([string]$Libelle, [string]$Suggestion = '') {
    $script:NbManquant++
    Write-Host '  [MANQUANT]  ' -ForegroundColor Red -NoNewline
    Write-Host $Libelle
    if ($Suggestion) { Write-Host "              -> à installer : $Suggestion" }
    $script:Recap.Add("  [MANQUANT]  $Libelle")
}

function Attention([string]$Libelle, [string]$Suggestion = '') {
    $script:NbAttention++
    Write-Host '  [ATTENTION] ' -ForegroundColor Yellow -NoNewline
    Write-Host $Libelle
    if ($Suggestion) { Write-Host "              -> suggestion : $Suggestion" }
    $script:Recap.Add("  [ATTENTION] $Libelle")
}

function Titre([string]$Texte) { Write-Host ''; Write-Host $Texte -ForegroundColor Cyan }

function Existe([string]$Commande) { [bool](Get-Command $Commande -ErrorAction SilentlyContinue) }

$SuggNode = 'winget install OpenJS.NodeJS.LTS   (ou https://nodejs.org, version LTS 22), puis rouvrir le terminal'
$SuggRust = 'winget install Rustlang.Rustup   (ou https://rustup.rs), puis rouvrir le terminal et lancer : rustup default stable-msvc'
$SuggBuildTools = 'winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
$SuggWebView2 = 'winget install Microsoft.EdgeWebView2Runtime   (ou https://developer.microsoft.com/microsoft-edge/webview2/)'

Write-Host "Vérification des prérequis VIGIE-Coop (mode : $Mode, système : Windows)" -ForegroundColor White
Write-Host "Aucune installation n'est effectuée par ce script."

# ---------------------------------------------------------------------------
# 1. Node.js et npm
# ---------------------------------------------------------------------------
Titre '1. Node.js et npm'
if (Existe 'node') {
    $NodeTexte = (& node -v 2>$null) -replace '^v', ''
    $NodeV = $null
    try { $NodeV = [version]($NodeTexte -replace '[^0-9.].*$', '') } catch { }
    if ($null -eq $NodeV) {
        Manquant "Node.js : version illisible ($NodeTexte)" $SuggNode
    } else {
        # Desktop (Vite 8) : ^20.19.0 || >=22.12.0 ; mobile (Vite 5) : ^18 || >=20
        $DesktopOk = ($NodeV.Major -eq 20 -and $NodeV.Minor -ge 19) -or ($NodeV.Major -eq 22 -and $NodeV.Minor -ge 12) -or ($NodeV.Major -ge 23)
        $MobileOk = ($NodeV.Major -eq 18) -or ($NodeV.Major -ge 20)
        if ($Mode -eq 'mobile') {
            if ($MobileOk) { Ok "Node.js $NodeTexte (mobile : 18+ ou 20+ requis)" }
            else { Manquant "Node.js $NodeTexte trop ancien pour le mobile (18+ ou 20+ requis)" $SuggNode }
        } else {
            if ($DesktopOk) { Ok "Node.js $NodeTexte (desktop : 20.19+ ou 22.12+ requis)" }
            else { Manquant "Node.js $NodeTexte incompatible avec Vite 8 du desktop (20.19+ ou 22.12+ requis ; 21.x refusé)" $SuggNode }
        }
    }
} else {
    Manquant 'Node.js introuvable' $SuggNode
}

if (Existe 'npm') { Ok "npm $(& npm -v 2>$null)" }
else { Manquant 'npm introuvable (normalement fourni avec Node.js)' $SuggNode }

if ($Mode -ne 'mobile') {
    # -----------------------------------------------------------------------
    # 2. Rust
    # -----------------------------------------------------------------------
    Titre '2. Rust (backend Tauri)'
    if ((Existe 'rustc') -and (Existe 'cargo')) {
        $RustcTexte = ((& rustc --version 2>$null) -split ' ')[1]
        $RustcV = $null
        try { $RustcV = [version]($RustcTexte -replace '-.*$', '') } catch { }
        if ($null -ne $RustcV -and $RustcV -ge $RustMin) { Ok "rustc $RustcTexte, $(& cargo --version 2>$null)" }
        else { Manquant "rustc $RustcTexte trop ancien (Tauri 2 exige $RustMin+)" 'rustup update stable' }
        if ($RustcTexte -match 'nightly|beta') { Attention "toolchain Rust non stable ($RustcTexte)" 'rustup default stable-msvc' }

        $Hote = "$(& rustc -vV 2>$null | Select-String '^host:')"
        if ($Hote -match 'msvc') { Ok "cible Rust MSVC ($($Hote -replace '^host:\s*', ''))" }
        else { Attention "cible Rust non MSVC ($Hote) : Tauri recommande la toolchain MSVC sous Windows" 'rustup default stable-msvc' }

        if (Existe 'rustup') {
            $Chaine = (& rustup show active-toolchain 2>$null | Select-Object -First 1)
            if ($Chaine -match '^stable') { Ok "toolchain active : $Chaine" }
            else { Attention "toolchain active non stable : $Chaine" 'rustup default stable-msvc' }
        } else {
            Attention 'rustup absent : impossible de confirmer la toolchain stable' $SuggRust
        }
    } else {
        Manquant 'rustc/cargo introuvables' $SuggRust
    }

    # -----------------------------------------------------------------------
    # 3. Dépendances système Windows (best effort)
    # -----------------------------------------------------------------------
    Titre '3. Dépendances système de Tauri 2 (détection au mieux)'

    # Build Tools C++ : vswhere est livré avec tout Visual Studio / Build Tools récent.
    $Vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $Vswhere) {
        $Chemin = & $Vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        if ($Chemin) { Ok "Build Tools C++ (MSVC) : $Chemin" }
        else { Manquant "Visual Studio présent mais sans le composant « Développement Desktop en C++ » (MSVC)" $SuggBuildTools }
    } elseif (Existe 'cl') {
        Ok 'compilateur MSVC (cl.exe) trouvé dans le PATH'
    } else {
        Manquant 'Build Tools Visual Studio (outils de génération C++) non détectés' $SuggBuildTools
    }

    # WebView2 : clé de registre du runtime Evergreen (machine 64/32 bits, puis utilisateur).
    $GuidWebView2 = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $Cles = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$GuidWebView2",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$GuidWebView2",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$GuidWebView2"
    )
    $VersionWebView2 = $null
    foreach ($Cle in $Cles) {
        $Pv = (Get-ItemProperty -Path $Cle -Name pv -ErrorAction SilentlyContinue).pv
        if ($Pv -and $Pv -ne '0.0.0.0') { $VersionWebView2 = $Pv; break }
    }
    if ($VersionWebView2) { Ok "WebView2 Runtime $VersionWebView2" }
    else { Manquant 'WebView2 Runtime non détecté (normalement présent sur Windows 10/11 à jour)' $SuggWebView2 }
}

# ---------------------------------------------------------------------------
# 4. Ports réseau
# ---------------------------------------------------------------------------
Titre '4. Ports réseau'

function Qui-Ecoute([int]$Port) {
    $Conn = $null
    if (Get-Command Get-NetTCPConnection -ErrorAction SilentlyContinue) {
        $Conn = Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($Conn) {
            $Proc = Get-Process -Id $Conn.OwningProcess -ErrorAction SilentlyContinue
            return "PID $($Conn.OwningProcess) $($Proc.ProcessName)"
        }
        return $null
    }
    $Ligne = netstat -ano -p TCP | Select-String "LISTENING" | Select-String ":$Port\s" | Select-Object -First 1
    if ($Ligne) { return ($Ligne.ToString().Trim() -split '\s+')[-1] -replace '^', 'PID ' }
    return $null
}

function Verifier-Port([int]$Port, [string]$Usage, [bool]$Obligatoire) {
    $Qui = Qui-Ecoute $Port
    $Sugg = "identifier : Get-NetTCPConnection -LocalPort $Port -State Listen ; arrêter : Stop-Process -Id <PID>"
    if ($Qui) {
        if ($Obligatoire) { Manquant "port $Port occupé ($Usage) : $Qui" $Sugg }
        else { Attention "port $Port occupé ($Usage) : $Qui" $Sugg }
    } else {
        Ok "port $Port libre ($Usage)"
    }
}

if ($Mode -ne 'mobile') {
    Verifier-Port $PortDesktop 'serveur Vite du desktop, strictPort' $true
    if ($env:TAURI_DEV_HOST) {
        Verifier-Port $PortHmr "HMR du desktop car TAURI_DEV_HOST=$($env:TAURI_DEV_HOST)" $true
        Attention 'TAURI_DEV_HOST est défini : le HMR du desktop prend le port 1421, le même que le serveur mobile (desktop/vite.config.ts, mobile/vite.config.ts) ; ne pas lancer les deux en même temps' 'Remove-Item Env:TAURI_DEV_HOST'
    }
    Verifier-Port $PortApi "API réseau du desktop pour le mobile ; si occupé, l'app démarre sans API" $false
}
if ($Mode -ne 'desktop') {
    Verifier-Port $PortMobile 'serveur Vite du mobile ; si occupé, Vite prendra le port suivant' $false
}

# ---------------------------------------------------------------------------
# 5. Assistant IA (optionnel)
# ---------------------------------------------------------------------------
if ($Mode -ne 'mobile') {
    Titre '5. Assistant IA local (optionnel)'
    $Modeles = @()
    $UrlOllama = 'http://localhost:11434'
    if (Test-Path $ConfigAssistant) {
        foreach ($Ligne in Get-Content $ConfigAssistant -Encoding UTF8) {
            if ($Ligne -match '^(model|fallback_model):\s*"?([^"#\s]*)"?') {
                if ($Matches[2]) { $Modeles += $Matches[2] }
            } elseif ($Ligne -match '^ollama_url:\s*"?([^"#\s]*)"?') {
                if ($Matches[1]) { $UrlOllama = $Matches[1] }
            }
        }
    } else {
        Attention 'config\assistant.yaml introuvable'
    }

    if (Existe 'ollama') {
        Ok "ollama présent ($(& ollama --version 2>$null | Select-Object -First 1))"
        $Noms = @()
        try {
            $Tags = Invoke-RestMethod -Uri "$UrlOllama/api/tags" -TimeoutSec 3 -ErrorAction Stop
            Ok "API Ollama joignable sur $UrlOllama"
            $Noms = @($Tags.models | ForEach-Object { $_.name })
        } catch {
            Attention "API Ollama injoignable sur $UrlOllama (service arrêté ?)" "démarrer l'application Ollama, ou : ollama serve"
            $Noms = @(& ollama list 2>$null)
        }
        foreach ($M in $Modeles) {
            if (($Noms -join "`n") -match [regex]::Escape($M)) { Ok "modèle $M" }
            else { Attention "modèle $M non téléchargé (environ 3 Go)" "ollama pull $M" }
        }
    } else {
        Attention "Ollama absent : l'application fonctionne, seul l'écran Assistant est désactivé" 'winget install Ollama.Ollama   (ou https://ollama.com/download)'
    }

    # -----------------------------------------------------------------------
    # 6. Espace disque (indicatif)
    # -----------------------------------------------------------------------
    Titre '6. Espace disque (indicatif)'
    try {
        $Lecteur = (Get-Item $Racine).PSDrive
        $LibreGo = [math]::Floor($Lecteur.Free / 1GB)
        if ($LibreGo -ge 8) { Ok "$LibreGo Go libres sur $($Lecteur.Name): (8 Go conseillés pour la compilation)" }
        else { Attention "$LibreGo Go libres seulement sur $($Lecteur.Name): (8 Go conseillés : target\debug pèse environ 7,5 Go)" "libérer de l'espace disque" }
    } catch { }
}

# ---------------------------------------------------------------------------
# Récapitulatif
# ---------------------------------------------------------------------------
Titre 'Récapitulatif'
$script:Recap | ForEach-Object { Write-Host $_ }
Write-Host ''
Write-Host "$($script:NbOk) OK, $($script:NbManquant) manquant(s) obligatoire(s), $($script:NbAttention) avertissement(s) optionnel(s)."

if ($script:NbManquant -gt 0) {
    Write-Host 'Prérequis obligatoires manquants : installer les éléments [MANQUANT] ci-dessus puis relancer ce script.' -ForegroundColor Red
    exit 1
}
Write-Host 'Tous les prérequis obligatoires sont présents.' -ForegroundColor Green
exit 0
