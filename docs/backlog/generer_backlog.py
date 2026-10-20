#!/usr/bin/env python3
"""Génère docs/backlog/VIGIE-Coop_backlog.xlsx (exigence CIF : backlog Excel par module).

Bibliothèque standard uniquement (pas d'openpyxl) : un .xlsx est une archive
zip de fichiers XML. Lancer depuis n'importe quel dossier :

    python3 -I docs/backlog/generer_backlog.py

Le fichier est écrit à côté de ce script, puis relu (dézippage et analyse de
chaque XML) pour vérifier qu'il est bien formé. Pour modifier le backlog,
éditer les tableaux SYNTHESE et MODULES ci-dessous puis relancer.

État décrit : branche integration/sprint1 au commit baa680f (21/10/2026).
"""

import os
import sys
import zipfile
import xml.etree.ElementTree as ET
from xml.sax.saxutils import escape

SORTIE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "VIGIE-Coop_backlog.xlsx")

# ---------------------------------------------------------------------------
# Feuille « Synthèse CIF »
# ---------------------------------------------------------------------------
EN_TETE_SYNTHESE = ["Code", "Exigence CIF", "Note estimée", "Justification (fichier cité)", "Prochaine action"]
LARGEURS_SYNTHESE = [8, 30, 14, 90, 60]

# Note : entier 0/1/2 pour le socle S, texte qualitatif pour l'architecture A.
SYNTHESE = [
    ("S01", "Reproductibilité", 1,
     "Scripts de vérification et de démarrage Windows/Linux (scripts/verifier-prerequis.*, scripts/demarrer-*.*, README.md §0) ; "
     "dépendances verrouillées (Cargo.lock, package-lock.json) ; installateur NSIS construit par GitHub Actions "
     "(.github/workflows/installateur-windows.yml). Pas de rust-toolchain.toml ; lancement sur poste vierge non encore constaté en revue.",
     "Tester l'installateur et les scripts sur un poste Windows vierge, consigner le résultat ; épingler la version de Rust."),
    ("S02", "Secrets", 1,
     "Aucun fichier secret versionné (recherche par nom de fichier dans l'historique). Mais mot de passe de démo « demo » en dur "
     "(desktop/src-tauri/src/auth.rs:65, mobile/src/auth.ts:8), jeton d'API en clair (api-token.txt) comparé en temps non constant "
     "(desktop/src-tauri/src/api.rs:89), pas de fichier de configuration d'exemple pour les secrets.",
     "Comparaison en temps constant (en cours sur une autre branche) ; retirer le mot de passe du client mobile ; recherche de secrets outillée (gitleaks) sur tout l'historique."),
    ("S03", "Authentification et rôles", 2,
     "Comptes en base, PBKDF2-HMAC-SHA256 600 000 itérations (auth.rs:33), blocage après 5 échecs (auth.rs:40), expiration 30 min "
     "(auth.rs:47) ; chaque commande métier appelle AuthState::exiger (auth.rs:240, rôle par commande : docs/API.md §7). "
     "Réserve : ré-authentification mobile vérifiée côté client (mobile/src/auth.ts:50-51) ; /api/sante public par choix.",
     "Ré-authentification mobile via l'API ; écran de gestion des comptes."),
    ("S04", "Chiffrement", 1,
     "Justification écrite et plan priorisé : docs/SECURITE_CHIFFREMENT.md. Aucune mesure en place : bases SQLite en clair, API HTTP "
     "en clair sur 0.0.0.0 (api.rs:141). Note relevée de 0 à 1 au titre de la justification écrite uniquement.",
     "Écoute sur 127.0.0.1 par défaut (en cours sur une autre branche) ; TLS sur l'API 4737 ; SQLCipher avec clé dans le coffre de l'OS."),
    ("S05", "API documentée", 2,
     "Contrat OpenAPI 3.1 docs/openapi.yaml (2 routes, schéma de sécurité x-vigie-token, exemples) ; docs/API.md : authentification §4, "
     "exemples curl et PowerShell §6, commandes Tauri internes et rôle exigé §7.",
     "Tenir openapi.yaml à jour à chaque nouvelle route (routes d'écriture mobile)."),
    ("S06", "Intégration au SI des SFD", 1,
     "Canevas d'import documenté (docs/IMPORT_CORE_BANKING.md) et CSV d'exemple (docs/exemples/). Mais l'import n'alimente que la base "
     "réseau : aucune écriture dans profil_transactions hors démo (profilage/demo.rs:78). Pas d'identifiant client au format CIF.",
     "Brancher l'import sur le profilage et les règles locales (en cours sur une autre branche) ; identifiant client au format CIF."),
    ("S07", "Fonctionnement dégradé", 1,
     "Application locale ; échec de l'API sans effet sur le desktop ; Service Worker mobile (mobile/public/sw.js) ; assistant désactivé "
     "proprement sans Ollama. config/performance.yaml n'est lu par aucun code ; pas de file d'attente ni de reprise démontrées.",
     "Scénario de coupure réseau démontrable (mobile) ; file d'attente des actions mobiles ; charger ou retirer performance.yaml."),
    ("S08", "Données", 2,
     "README des données docs/DONNEES.md (origine, part fabriquée, réamorçage) ; option VIGIE_DONNEES_DEMO=0 (desktop/src-tauri/src/demo_mode.rs:10) ; "
     "données de démo fictives ; seule donnée réelle : liste ONU publique. Hors critère mais à suivre : sauvegarde et conservation 10 ans.",
     "Sauvegarde locale et politique de conservation (cadre réglementaire, 10 ans)."),
    ("S09", "Tests", 2,
     "112 tests Rust, dont 2 ignorés (déclaration_soupcon.rs:1719, fiche_analyse.rs:438) ; CI GitHub Actions verte (.github/workflows/ci.yml, "
     "cargo test --locked + tsc --noEmit desktop et mobile ; constaté avec gh run list le 21/10/2026). Aucun test frontend ni de bout en bout.",
     "Tests de bout en bout du parcours critique ; mettre à jour docs/TESTS.md (inventaire et statut de la CI périmés)."),
    ("S10", "Conformité et explicabilité", 2,
     "Détection déterministe et expliquée ; catalogue de 54 règles avec fondement, garde-fou par test (catalogue.rs) ; aucun blocage automatique. "
     "Réserves : 9 règles implémentées, 17 partielles, 27 planifiées, 1 hors périmètre ; références légales non relues par un juriste.",
     "Validation juridique (loi 2018-17 / loi 2024-01) ; compléter les règles partielles."),
    ("S11", "Traçabilité", 2,
     "Journal en ajout seul vigie-coop-journal.sqlite : déclencheurs refusant UPDATE/DELETE (migrations/015_journal_audit.sql:35-44), "
     "chaînage SHA-256 vérifiable (journal.rs:185), connexions, décisions, lancements de détection, exports PDF (lib.rs, appels journal.tracer).",
     "Ancrage externe de la dernière empreinte ; remontée des actions mobiles."),
    ("S12", "Dossier technique", 1,
     "docs/dossier-technique/ (ARCHITECTURE, TRL, BMC, ECARTS), docs/API.md, docs/openapi.yaml. BMC encore partiel (11 mentions « À compléter », BMC.md) ; "
     "pièces citées par le README absentes (logo.png, Note_presentation_projet.pdf).",
     "Compléter le BMC avec l'équipe ; ajouter ou retirer les pièces manquantes."),
    ("S13", "Démonstration", 1,
     "Parcours scénarisé (README.md §0, README_PITCH_DEMO.md, docs/LISEZ-MOI-TESTEURS.md) ; mais l'alerte vedette al-011 est codée en dur "
     "(desktop/src/data/mock.ts:36) et n'est produite par aucun moteur.",
     "Produire l'alerte MEDJI par les moteurs à partir d'un import (en cours sur une autre branche) ; démonstration à blanc chronométrée (8 min)."),
    ("A01", "Plateforme multi-réseaux", "Partielle",
     "Chaque compte porte réseau, Coopec et agence (auth.rs, A05) ; mais texte libre, sans table des réseaux ni cloisonnement ; pays et sources non paramétrés à l'installation.",
     "Référentiel réseaux/agences ; paramétrage du pays et des sources à l'installation."),
    ("A02", "Rôles et séparation des tâches", "Partielle",
     "Deux rôles seulement, front et conformité (auth.rs:69-72), vérifiés côté Rust. Pas de rôles distincts d'analyse, contrôle, validation.",
     "Ajouter les rôles de validation et de contrôle ; filtrer les données par fonction."),
    ("A03", "Workflow paramétrable", "Absente",
     "Les règles locales sont paramétrables (regles.rs), mais aucun circuit de traitement (étapes, niveaux de validation) n'est configurable.",
     "Concevoir un circuit de validation décrit en configuration."),
    ("A04", "Données réparties", "Absente",
     "Quatre bases SQLite locales, une seule instance ; aucune prise en charge de bases découpées par zone.",
     "À cadrer avec la CIF (point d'arbitrage sur l'hébergement)."),
    ("A05", "Traçabilité par origine", "Conforme (est.)",
     "Rattachement réseau/Coopec/agence recopié dans chaque ligne du journal et dans l'empreinte (journal.rs, commit baa680f). Réserve : rattachement fictif, un seul réseau en démo.",
     "Référentiel des origines (lié à A01)."),
    ("A06", "Intégration des données", "Partielle",
     "Import CSV/Excel par lot selon un canevas documenté (docs/IMPORT_CORE_BANKING.md) ; pas d'API core banking ; transactions importées non utilisées par la détection.",
     "Brancher l'import sur la détection ; import planifié."),
    ("A07", "IA sous contrôle humain", "Partielle",
     "L'assistant n'intervient qu'en aval, sans décision (test assistant/tools.rs) ; citation des catégories de données demandée par le prompt (assistant/prompt.rs:33) mais non contrôlée par le code.",
     "Afficher la source de chaque affirmation ; journaliser la confirmation ou le rejet par le responsable."),
    ("A08", "Hygiène technique", "Partielle",
     "UUID v4 pour les nouvelles lignes du journal (journal.rs:139) ; dates fr-FR ; libellés en français. Autres tables : identifiants existants, audit complet non fait.",
     "Audit des identifiants et des formats de date sur tous les écrans."),
    ("A09", "Versions livrables", "Partielle",
     "Installateur NSIS en artefact de CI (installateur-windows.yml) ; version 0.1.0 (tauri.conf.json:4) ; aucun tag ni Release ; installateur non signé ; pas d'APK.",
     "Tag v0.1.0 et Release GitHub avec l'installateur ; signature ; APK ou PWA empaquetée."),
    ("A10", "Réactivité perçue", "Absente",
     "Réponses de l'assistant non diffusées au fil de l'eau (assistant/ollama.rs:147, stream: false) ; pas de notification de fin de traitement par lots (supposé, non recherché en détail).",
     "Diffusion progressive des réponses de l'assistant ; notification de fin d'import."),
]

# ---------------------------------------------------------------------------
# Feuilles par module
# ---------------------------------------------------------------------------
EN_TETE_MODULE = ["ID", "Exigence CIF", "Récit utilisateur ou tâche", "Critère d'acceptation",
                  "Priorité", "Statut", "Sprint", "Preuve (fichier ou commit)", "Responsable"]
LARGEURS_MODULE = [10, 12, 55, 50, 10, 11, 16, 50, 16]

AR, S1, S2, S3, AP = "Avant reprise", "Sprint 1", "Sprint 2", "Sprint 3 (proposé)", "À planifier"
H, M, B = "Haute", "Moyenne", "Basse"
F, C, A = "Fait", "En cours", "À faire"

# Chaque ligne : (ID, exigence, récit, critère, priorité, statut, sprint, preuve)
MODULES = [
    ("Authentification et rôles", [
        ("AUTH-01", "S03", "En tant qu'agent, je me connecte avec un compte dont le mot de passe n'est stocké que sous forme d'empreinte.",
         "Empreinte PBKDF2-HMAC-SHA256, 600 000 itérations, en base vigie-coop-auth.sqlite.", H, F, S2,
         "desktop/src-tauri/src/auth.rs:33 ; migrations/014_auth_schema.sql ; commit e479b10"),
        ("AUTH-02", "S03", "Le backend vérifie la session et le rôle sur chaque commande métier, jamais le frontend seul.",
         "Une commande appelée sans session ou avec un rôle insuffisant est refusée par Rust.", H, F, S2,
         "auth.rs:240 (AuthState::exiger) ; docs/API.md §7 ; commit e479b10"),
        ("AUTH-03", "S03", "Bloquer un compte après des échecs répétés.",
         "5 échecs consécutifs bloquent le compte 60 s.", M, F, S2, "auth.rs:40-41 ; tests auth.rs"),
        ("AUTH-04", "S03", "Expirer la session après inactivité ; le verrou d'écran bloque aussi les commandes côté Rust.",
         "Après 30 min sans commande, toute commande exige le mot de passe.", M, F, S2, "auth.rs:47 ; lib.rs (verrouillage, deverrouillage)"),
        ("AUTH-05", "S02/S03", "Sans données de démo, aucun compte prédéfini : création du premier compte de conformité.",
         "VIGIE_DONNEES_DEMO=0 : écran de création, mot de passe de 12 caractères minimum.", M, F, S2,
         "desktop/src-tauri/src/demo_mode.rs ; desktop/IDENTIFIANTS_DEMO.md ; commit 70acf00"),
        ("AUTH-06", "A05", "Chaque compte porte son réseau, sa Coopec et son agence.",
         "Rattachement présent sur le compte et recopié dans le journal.", M, F, S2, "auth.rs ; commit baa680f"),
        ("AUTH-07", "S03", "En tant que responsable conformité, je gère les comptes (création, désactivation, changement de mot de passe).",
         "Écran de gestion des comptes réservé à la conformité, chaque action journalisée.", H, A, S3, "Écart : ECARTS.md S03"),
        ("AUTH-08", "S03", "La ré-authentification mobile est vérifiée par le poste, pas par le téléphone.",
         "Le code saisi sur mobile est contrôlé par l'API ; plus de mot de passe dans le code mobile.", H, A, S3,
         "Écart : mobile/src/auth.ts:8 et :50-51"),
        ("AUTH-09", "S02", "Retirer le mot de passe de démonstration du code source.",
         "Plus de littéral « demo » dans auth.rs hors tests ; mot de passe de démo fourni hors dépôt ou généré.", M, A, AP,
         "Écart : desktop/src-tauri/src/auth.rs:65"),
        ("AUTH-10", "A02", "Séparer les fonctions : enregistrement, analyse, contrôle, validation.",
         "Au moins un rôle de validation distinct de l'analyste ; chaque profil ne voit que ses données.", M, A, AP,
         "Écart : deux rôles seulement (auth.rs:69-72)"),
        ("AUTH-11", "A01", "Référentiel des réseaux, Coopec et agences au lieu d'un texte libre.",
         "Table des origines ; un compte ne peut être rattaché qu'à une agence existante.", M, A, AP, "Écart : ECARTS.md §4 A05"),
    ]),
    ("Journal d'audit", [
        ("JRN-01", "S11", "Les actions et décisions sont inscrites dans un journal que l'utilisateur ne peut pas modifier.",
         "UPDATE et DELETE refusés par déclencheurs SQLite.", H, F, S2,
         "migrations/015_journal_audit.sql:35-44 ; commit af72cdf"),
        ("JRN-02", "S11", "En tant qu'agent de conformité, je vérifie l'intégrité du journal depuis l'écran « Journal d'audit ».",
         "Chaînage SHA-256 ; la vérification signale toute ligne altérée.", H, F, S2,
         "desktop/src-tauri/src/journal.rs:185 ; desktop/src/views/conformite/journal.ts"),
        ("JRN-03", "S11", "Journaliser connexions, refus, verrouillages, accusés de lecture, consultations, décisions, imports, exports PDF, règles et configuration.",
         "Chaque commande concernée appelle journal.tracer avec l'acteur de la session.", H, F, S2,
         "desktop/src-tauri/src/lib.rs (appels journal.tracer, ex. :117, :435, :637, :722)"),
        ("JRN-04", "S11/A05", "Journaliser les lancements de détection avec le nombre d'alertes produites.",
         "Lignes verification_* (sanctions, PPE, profils, règles, rapprochements, réseau).", M, F, S2,
         "lib.rs:157, :273, :340, :394, :602 ; commit baa680f"),
        ("JRN-05", "A05", "Chaque ligne porte réseau, Coopec et agence, inclus dans l'empreinte.",
         "Format 2 du journal ; empreinte recalculée avec le rattachement.", M, F, S2, "journal.rs ; commit baa680f"),
        ("JRN-06", "A08", "Identifiant UUID v4 pour chaque nouvelle ligne.", "Champ uuid valide (test).", B, F, S2, "journal.rs:139, test :374"),
        ("JRN-07", "S11", "Ancrer la dernière empreinte hors de la base (export périodique signé).",
         "La suppression des dernières lignes ou la réécriture de la chaîne devient détectable.", M, A, AP, "Écart : ECARTS.md S11"),
        ("JRN-08", "S11", "Remonter les actions faites sur mobile dans le journal du poste.",
         "Une prise en charge mobile apparaît au journal avec l'agent.", M, A, AP, "Écart : API en lecture seule (desktop/src-tauri/src/api.rs)"),
        ("JRN-09", "S08/S11", "Sauvegarder le journal et les bases ; conservation dix ans.",
         "Sauvegarde planifiée et restauration testée.", H, A, S3, "Écart : backlog.md §2.1"),
    ]),
    ("Criblage sanctions et listes", [
        ("SAN-01", "S10", "Cribler une identité sur la liste consolidée ONU embarquée.",
         "Instantané embarqué (736 personnes, 275 entités) ; correspondances proposées, jamais de blocage automatique.", H, F, AR,
         "desktop/src-tauri/src/watchlist_onu.rs ; identity.rs"),
        ("SAN-02", "S08", "Mettre à jour la liste ONU depuis l'écran ; les radiations sont désactivées, pas effacées.",
         "Import XML ONU ; refus d'un fichier non-ONU (test).", M, F, AR, "watchlist_onu.rs (3 tests)"),
        ("SAN-03", "S11", "Les recherches de criblage et les décisions sur correspondance sont journalisées.",
         "Lignes recherche_criblage et décisions au journal.", H, F, S2, "lib.rs:186 ; commit baa680f"),
        ("SAN-04", "S08", "Mettre à jour automatiquement la liste ONU (téléchargement planifié).",
         "Date de la dernière mise à jour affichée ; alerte si la liste a plus de N jours.", M, A, AP, "backlog.md §2.3"),
        ("SAN-05", "S10", "Étiqueter la liste grise GAFI comme indicateur de risque et reporter la plénière d'octobre 2026.",
         "Catalogue distinguant liste noire (obligation) et liste grise (indicateur).", M, A, AP, "backlog.md §2.5 ; profilage.rs (listes GAFI)"),
        ("SAN-06", "S13", "Faire apparaître les correspondances de sanctions dans la file des alertes.",
         "La file des alertes inclut les sanctions en attente.", M, A, AP, "Écart E7 (ECARTS.md §2)"),
    ]),
    ("PPE", [
        ("PPE-01", "S10", "Détecter une PPE par la fonction déclarée (9 catégories UMOA).",
         "Ministre et DG d'entreprise publique reconnus, DG privé rejeté (tests).", H, F, AR, "desktop/src-tauri/src/ppe.rs (7 tests)"),
        ("PPE-02", "S10", "Propager le statut aux membres de la famille déclarés (rangs 3 à 5).",
         "Père, enfant, fratrie détectés (tests).", M, F, AR, "ppe.rs"),
        ("PPE-03", "A07", "La validation d'une PPE exige une décision humaine et l'origine du patrimoine.",
         "Approbation refusée sans origine du patrimoine ; décision et rejet journalisés.", H, F, "Avant reprise / Sprint 2",
         "ppe.rs (test) ; lib.rs:365, :383"),
        ("PPE-04", "S08", "Remplacer le référentiel PPE fictif par une source réelle.",
         "Source officielle identifiée, date de mise à jour tracée.", M, A, AP, "Écart : migrations/007_ppe_seed.sql (fictif)"),
        ("PPE-05", "S10", "Propager au conjoint déclaré (rang 2).", "Cas conjoint couvert par un test.", B, A, AP, "backlog.md §2.5"),
        ("PPE-06", "S10", "Traiter l'ambiguïté de parenté (plusieurs clients portant le nom déclaré).",
         "Proposition multiple soumise à l'agent, jamais de rattachement silencieux.", B, A, AP, "backlog.md §2.5"),
    ]),
    ("Rapprochement d'identités", [
        ("RAP-01", "S10", "Rapprocher des dossiers : blocage puis confrontation pondérée, variantes phonétiques fon et yoruba.",
         "Jaro-Winkler, Levenshtein, ordre des noms, initiales (tests).", H, F, AR, "desktop/src-tauri/src/identity.rs (19 tests)"),
        ("RAP-02", "S10", "Rechercher les doublons avant la création d'un membre.", "Doublon probable signalé avant création.", H, F, AR, "identity.rs ; lib.rs:199 (journalisé)"),
        ("RAP-03", "S10", "Former des groupes d'identité à partir des seules fusions confirmées.", "Union-find, fusions en chaîne (tests).", M, F, AR, "identity.rs"),
        ("RAP-04", "S11", "Journaliser les décisions de rapprochement.", "Ligne decision_rapprochement au journal.", H, F, S2, "lib.rs:298"),
        ("RAP-05", "S06", "Adopter un identifiant client au format CIF.", "Identifiant CIF présent dans l'import et dans les dossiers.", H, A, S3,
         "Écart : identifiant actuel = NPI (backlog.md §2.3)"),
        ("RAP-06", "S06", "Écrire le transport vers identification-module (RetourModuleAvalDto).",
         "Signaux transmis et accusés de réception tracés.", M, A, AP, "lib.rs (signaux_module_aval) ; backlog.md §2.3"),
    ]),
    ("Profilage comportemental", [
        ("PRO-01", "S10", "Calculer une baseline par client et signaler les écarts (clôture de Tukey) et les seuils légaux (9, 15, 20 M FCFA).",
         "Alertes expliquées par leurs facteurs (tests).", H, F, AR, "desktop/src-tauri/src/profilage.rs (14 tests)"),
        ("PRO-02", "S10", "Consolider les comptes d'une même personne.", "Cumul consolidé sur deux comptes (KOUASSI Bernard).", M, F, AR, "profilage/demo.rs (pc-kouassi, pc-kouassi-2)"),
        ("PRO-03", "S11", "Journaliser les consultations de profil et les lancements de détection.", "Lignes consultation_profil et verification_profils.", M, F, S2, "lib.rs:394, :435"),
        ("PRO-04", "S06", "Alimenter le profilage avec les transactions importées du core banking.",
         "Un import de transactions produit des alertes de profil.", H, C, S2, "Écart : seule écriture dans profil_transactions = profilage/demo.rs:78 ; travail sur une autre branche"),
        ("PRO-05", "S10", "Gérer l'IQR nul et les distributions asymétriques.", "Pas de fausse alerte sur des dépôts identiques (test).", M, A, AP, "backlog.md §2.5"),
        ("PRO-06", "S07", "Appliquer ou retirer les budgets de config/performance.yaml.", "Le fichier est lu par le code, ou retiré des promesses.", B, A, AP, "Écart : aucun code ne lit performance.yaml"),
    ]),
    ("Règles locales", [
        ("REG-01", "A03", "En tant que Coopec, je définis mes règles (montant, période) sans modifier le code.",
         "Règle créée à l'écran, phrase générée, jamais de blocage.", H, F, AR, "desktop/src-tauri/src/regles.rs (7 tests)"),
        ("REG-02", "S11", "Versionner les règles et journaliser création, modification et statut.", "Historique complet ; lignes au journal.", M, F, "Avant reprise / Sprint 2", "regles.rs ; lib.rs:539, :553, :567"),
        ("REG-03", "S06", "Évaluer les règles sur les transactions importées.", "Une règle se déclenche sur un import réel.", H, C, S2, "Écart : lib.rs:593-602 lit profil_transactions ; lié à PRO-04"),
        ("REG-04", "A03", "Paramétrer un circuit de validation (étapes, niveaux selon le montant).", "Circuit décrit en configuration, sans code.", M, A, AP, "Exigence A03 absente"),
    ]),
    ("Catalogue de détection", [
        ("CAT-01", "S10", "Documenter chaque règle avec son fondement ; distinguer obligation légale et indicateur.",
         "54 règles et 8 scénarios ; garde-fou par test.", H, F, AR, "desktop/src-tauri/src/catalogue.rs (5 tests)"),
        ("CAT-02", "S10", "Compléter les 17 règles partielles.", "Statut Implemente pour chacune, avec test.", M, A, AP,
         "catalogue.rs : 9 Implemente, 17 Partiel, 27 Planifie, 1 HorsPerimetre"),
        ("CAT-03", "S10", "Faire valider les références légales par un juriste (loi 2018-17 / loi 2024-01).", "Avis écrit joint au dossier.", H, A, S3, "backlog.md §2.1"),
    ]),
    ("Import core banking", [
        ("IMP-01", "S06/A06", "Importer comptes et transactions (CSV, Excel) avec rapport d'erreurs ligne par ligne.",
         "Lot atomique, au plus 30 erreurs détaillées à l'écran.", H, F, AR, "desktop/src-tauri/src/network.rs:411"),
        ("IMP-02", "S06/A06", "Documenter le canevas d'import et fournir des fichiers d'exemple.",
         "Colonnes, alias, formats de montant et de date documentés ; CSV d'exemple et CSV d'erreurs.", H, F, S1,
         "docs/IMPORT_CORE_BANKING.md ; docs/exemples/ ; commit 93760e8"),
        ("IMP-03", "S06", "Analyser les montants sans ambiguïté (séparateurs).", "Montants ambigus rejetés avec message.", M, F, S1, "commit bfcda18"),
        ("IMP-04", "S11", "Journaliser chaque import.", "Ligne d'import au journal avec l'agent.", M, F, S2, "lib.rs:83-94"),
        ("IMP-05", "S06", "Brancher l'import sur le profilage et les règles locales.", "Voir PRO-04 et REG-03.", H, C, S2, "docs/IMPORT_CORE_BANKING.md §9"),
        ("IMP-06", "A06", "Importer automatiquement selon un calendrier ; récupération par API si le SFD en dispose.", "Import planifié démontré.", M, A, AP, "Exigence A06"),
    ]),
    ("Rapports et déclarations PDF", [
        ("PDF-01", "S10", "Exporter un rapport d'alerte en PDF.", "PDF valide (en-tête %PDF-, test).", M, F, AR, "desktop/src-tauri/src/reports.rs"),
        ("PDF-02", "S10", "Pré-remplir et exporter la Fiche d'Analyse de Soupçon.", "PDF valide ; refus pour un acteur hors conformité (test).", H, F, AR, "fiche_analyse.rs"),
        ("PDF-03", "S10", "Établir la Déclaration de Soupçon CENTIF, jamais transmise automatiquement.", "18 indices du formulaire présents (test).", H, F, AR, "declaration_soupcon.rs"),
        ("PDF-04", "S11", "Journaliser chaque export PDF.", "Lignes export_* au journal.", H, F, S2, "lib.rs:117, :131, :145"),
        ("PDF-05", "S09", "Rendre portable la génération des PDF de démo (tests ignorés par défaut).", "Tests #[ignore] à lancer explicitement.", B, F, S1,
         "declaration_soupcon.rs:1719, fiche_analyse.rs:438 ; commit c5da6c1"),
        ("PDF-06", "S04", "Protéger les PDF exportés (dossier, chiffrement).", "Mesure M6 de docs/SECURITE_CHIFFREMENT.md appliquée.", M, A, AP, "docs/SECURITE_CHIFFREMENT.md §4 M6"),
    ]),
    ("Assistant IA local", [
        ("IA-01", "A07", "L'assistant explique une alerte à partir du contexte fourni par le backend, sans décider.",
         "Boucle locale uniquement ; recommandations sans décision (test).", M, F, AR, "desktop/src-tauri/src/assistant/ (9 tests)"),
        ("IA-02", "S07", "Si Ollama manque, l'assistant se désactive proprement.", "Message d'indisponibilité, reste de l'application fonctionnel.", M, F, AR, "lib.rs ; docs/LISEZ-MOI-TESTEURS.md §4"),
        ("IA-03", "A07", "Afficher la source de chaque affirmation et faire confirmer par un responsable.", "Source visible ; confirmation ou rejet journalisés.", M, A, AP, "assistant/prompt.rs:33 (consigne seulement)"),
        ("IA-04", "A10", "Diffuser la réponse au fil de l'eau avec notification de fin.", "Premier texte affiché avant la fin du calcul.", B, A, AP, "Écart : assistant/ollama.rs:147 (stream: false)"),
    ]),
    ("API mobile et PWA", [
        ("API-01", "S05", "Décrire l'API 4737 par un contrat OpenAPI avec authentification et exemples.", "openapi.yaml valide, exemples curl et PowerShell.", H, F, S1,
         "docs/openapi.yaml ; docs/API.md ; commit e747ede"),
        ("API-02", "S03", "Refuser l'accès aux données sans jeton d'appairage.", "/api/sanctions sans jeton : 401.", H, F, AR, "desktop/src-tauri/src/api.rs:83-93"),
        ("API-03", "S02/S04", "Comparer le jeton en temps constant.", "Plus de comparaison == sur le jeton.", H, C, S2, "Écart : api.rs:89 ; travail sur une autre branche"),
        ("API-04", "S04", "Écouter sur 127.0.0.1 par défaut, réseau local sur action explicite.", "Pas d'écoute 0.0.0.0 au démarrage.", H, C, S2, "Écart : api.rs:141 ; travail sur une autre branche"),
        ("API-05", "S04", "Chiffrer l'API par TLS.", "Mobile joint le poste en HTTPS.", H, A, S3, "docs/SECURITE_CHIFFREMENT.md M3"),
        ("API-06", "S07", "Mobile : pas de cache des réponses API, heure en UTC.", "Service Worker sans cache /api/.", M, F, S1, "commit 4373198 ; mobile/public/sw.js"),
        ("API-07", "S07", "Trancher HTTPS / hors ligne (certificat local ou Android natif) et démontrer une coupure réseau.", "Démonstration avec coupure réseau.", M, A, AP, "backlog.md §2.4"),
        ("API-08", "S11", "Routes d'écriture pour remonter les actions mobiles.", "Voir JRN-08.", M, A, AP, "backlog.md §2.4"),
    ]),
    ("Livraison et CI", [
        ("LIV-01", "S09", "Exécuter les tests à chaque push.", "CI : cargo test --locked, tsc --noEmit desktop et mobile ; verte.", H, F, S1,
         ".github/workflows/ci.yml ; commit c4eeaac"),
        ("LIV-02", "A09", "Construire l'installateur Windows NSIS par GitHub Actions.", "Artefact .exe produit après les tests sous Windows.", H, F, S2,
         ".github/workflows/installateur-windows.yml ; commit 7980a0e"),
        ("LIV-03", "S01", "Scripts de vérification des prérequis et de démarrage (Windows, Linux).", "Le script vérifie sans rien installer.", H, F, S1,
         "scripts/ ; README.md §0 ; commit 2c82b22"),
        ("LIV-04", "S01", "Épingler la version de Rust (rust-toolchain.toml).", "Fichier présent, utilisé par la CI.", M, A, AP, "Absent du dépôt"),
        ("LIV-05", "A09", "Tag de version et Release GitHub avec l'installateur.", "Release v0.1.0 téléchargeable.", H, A, S3, "Aucun tag (git tag vide)"),
        ("LIV-06", "A09", "Signer l'installateur.", "Pas d'avertissement SmartScreen.", M, A, AP, "docs/LISEZ-MOI-TESTEURS.md §1"),
        ("LIV-07", "A09", "Livrer un paquet mobile (APK ou PWA empaquetée).", "Paquet installable déposé avec la version.", M, A, AP, "Exigence A09"),
        ("LIV-08", "S01", "Constater l'installation sur un poste Windows vierge.", "Procès-verbal de test joint au dossier.", H, A, S3, "docs/LISEZ-MOI-TESTEURS.md"),
        ("LIV-09", "S09", "Ajouter des tests frontend et un test de bout en bout du parcours critique.", "Test exécuté en CI.", M, A, AP, "docs/TESTS.md"),
    ]),
    ("Documentation", [
        ("DOC-01", "S12", "Dossier technique : architecture, TRL, BMC, écarts.", "Pièces dans docs/dossier-technique/.", H, F, S1, "commit 8c16776"),
        ("DOC-02", "S08", "README des données (origine, part fabriquée).", "docs/DONNEES.md.", H, F, S1, "commit 699e062"),
        ("DOC-03", "S04", "Justification écrite et plan de chiffrement.", "docs/SECURITE_CHIFFREMENT.md.", H, F, S1, "commit 12542a5"),
        ("DOC-04", "Charte", "Couleurs du desktop issues des jetons CSS.", "Aucune couleur littérale hors tokens.css (CSS desktop).", M, F, S1, "docs/CHARTE_COULEURS.md ; commit 07cb1a8"),
        ("DOC-05", "S12", "Backlog Excel par module et synthèse CIF.", "Ce fichier, régénérable par script.", H, F, S2, "docs/backlog/"),
        ("DOC-06", "S12", "Réévaluer ECARTS.md à chaque sprint.", "Grille S01–S13 et A01–A10 à jour.", H, F, S2, "docs/dossier-technique/ECARTS.md"),
        ("DOC-07", "S12", "Compléter le BMC (blocs commerciaux).", "Plus de mention « À compléter ».", M, A, S3, "docs/dossier-technique/BMC.md"),
        ("DOC-08", "S12", "Ajouter ou retirer les pièces citées absentes (logo.png, Note_presentation_projet.pdf).", "README cohérent avec le dépôt.", B, A, AP, "Écart E10"),
        ("DOC-09", "S09", "Mettre à jour docs/TESTS.md (112 tests, CI exécutée).", "Inventaire et statut de la CI exacts.", M, A, S3, "docs/TESTS.md (indique 75 tests et une CI jamais exécutée)"),
        ("DOC-10", "S13", "Réaligner le scénario de démo sur ce que les moteurs produisent (MEDJI, KOUASSI).", "Scénario sans étape impossible.", H, C, S2, "Écarts E2, E3 ; desktop/src/data/mock.ts:36"),
        ("DOC-11", "Charte", "Brancher le kit officiel CIF (logo, polices, jetons) dès réception.", "Points 01 à 10 de la charte vérifiés.", M, A, AP, "docs/CHARTE_COULEURS.md §5"),
    ]),
]

# ---------------------------------------------------------------------------
# Écriture XLSX
# ---------------------------------------------------------------------------
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
NS_R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def colonne(i):
    """0 -> A, 25 -> Z, 26 -> AA."""
    lettres = ""
    i += 1
    while i:
        i, reste = divmod(i - 1, 26)
        lettres = chr(65 + reste) + lettres
    return lettres


def texte(valeur):
    propre = "".join(ch for ch in str(valeur) if ch in "\t\n" or ord(ch) >= 32)
    return escape(propre)


def cellule(ref, valeur, style):
    if isinstance(valeur, (int, float)):
        return f'<c r="{ref}" s="{style}"><v>{valeur}</v></c>'
    return f'<c r="{ref}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{texte(valeur)}</t></is></c>'


def feuille(en_tete, lignes, largeurs, total=None):
    nb_col = len(en_tete)
    derniere = colonne(nb_col - 1)
    xml = [f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<worksheet xmlns="{NS}" xmlns:r="{NS_R}">']
    xml.append('<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/>'
               '<selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView></sheetViews>')
    xml.append('<sheetFormatPr defaultRowHeight="15"/><cols>')
    for i, largeur in enumerate(largeurs):
        xml.append(f'<col min="{i + 1}" max="{i + 1}" width="{largeur}" customWidth="1"/>')
    xml.append('</cols><sheetData>')
    xml.append('<row r="1">' + "".join(cellule(f"{colonne(i)}1", v, 1) for i, v in enumerate(en_tete)) + '</row>')
    for n, ligne in enumerate(lignes, start=2):
        xml.append(f'<row r="{n}">' + "".join(cellule(f"{colonne(i)}{n}", v, 2) for i, v in enumerate(ligne)) + '</row>')
    fin = len(lignes) + 1
    if total is not None:
        libelle, colonne_somme, premiere, derniere_ligne, valeur = total
        n = fin + 1
        xml.append(f'<row r="{n}">{cellule(f"B{n}", libelle, 1)}'
                   f'<c r="{colonne_somme}{n}" s="1"><f>SUM({colonne_somme}{premiere}:{colonne_somme}{derniere_ligne})</f><v>{valeur}</v></c></row>')
    xml.append('</sheetData>')
    xml.append(f'<autoFilter ref="A1:{derniere}{fin}"/>')
    xml.append('<pageMargins left="0.5" right="0.5" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>')
    return "".join(xml), f"$A$1:${derniere}${fin}"


STYLES = f'''<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="{NS}">
<fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>
<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFD9E2F3"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="3">
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf>
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf>
</cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>'''


def verifier_donnees():
    noms = [nom for nom, _ in MODULES]
    assert len(set(noms)) == len(noms), "noms de feuilles en double"
    for nom in noms + ["Synthèse CIF"]:
        assert len(nom) <= 31 and not any(c in nom for c in '[]:*?/\\'), f"nom de feuille invalide : {nom}"
    ids = [l[0] for _, lignes in MODULES for l in lignes]
    assert len(set(ids)) == len(ids), "ID en double"
    for _, lignes in MODULES:
        for l in lignes:
            assert len(l) == 8, f"ligne incomplète : {l[0]}"
            assert l[4] in (H, M, B), f"priorité invalide : {l[0]}"
            assert l[5] in (F, C, A), f"statut invalide : {l[0]}"


def generer():
    verifier_donnees()
    socle = [l for l in SYNTHESE if l[0].startswith("S")]
    total_socle = sum(l[2] for l in socle)
    feuilles = [("Synthèse CIF",) + feuille(EN_TETE_SYNTHESE, SYNTHESE, LARGEURS_SYNTHESE,
                                           total=("Total socle estimé (sur 26)", "C", 2, 1 + len(socle), total_socle))]
    for nom, lignes in MODULES:
        feuilles.append((nom,) + feuille(EN_TETE_MODULE, [l + ("",) for l in lignes], LARGEURS_MODULE))

    types = ['<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
             '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
             '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
             '<Default Extension="xml" ContentType="application/xml"/>'
             '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
             '<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>']
    rels_classeur = ['<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                     '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">']
    feuilles_xml, noms_definis = [], []
    for i, (nom, _, plage) in enumerate(feuilles, start=1):
        types.append(f'<Override PartName="/xl/worksheets/sheet{i}.xml" '
                     'ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>')
        rels_classeur.append(f'<Relationship Id="rId{i}" '
                             'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" '
                             f'Target="worksheets/sheet{i}.xml"/>')
        feuilles_xml.append(f'<sheet name="{texte(nom)}" sheetId="{i}" r:id="rId{i}"/>')
        nom_cite = texte(nom.replace("'", "''"))
        noms_definis.append(f'<definedName name="_xlnm._FilterDatabase" localSheetId="{i - 1}" hidden="1">\'{nom_cite}\'!{plage}</definedName>')
    n = len(feuilles)
    rels_classeur.append(f'<Relationship Id="rId{n + 1}" '
                         'Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>')
    types.append('</Types>')
    rels_classeur.append('</Relationships>')
    classeur = (f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<workbook xmlns="{NS}" xmlns:r="{NS_R}">'
                '<bookViews><workbookView activeTab="0"/></bookViews>'
                f'<sheets>{"".join(feuilles_xml)}</sheets><definedNames>{"".join(noms_definis)}</definedNames></workbook>')
    rels_racine = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
                   '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
                   '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" '
                   'Target="xl/workbook.xml"/></Relationships>')

    with zipfile.ZipFile(SORTIE, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("[Content_Types].xml", "".join(types))
        archive.writestr("_rels/.rels", rels_racine)
        archive.writestr("xl/workbook.xml", classeur)
        archive.writestr("xl/_rels/workbook.xml.rels", "".join(rels_classeur))
        archive.writestr("xl/styles.xml", STYLES)
        for i, (_, contenu, _) in enumerate(feuilles, start=1):
            archive.writestr(f"xl/worksheets/sheet{i}.xml", contenu)
    return total_socle


def relire():
    """Dézippe le fichier produit, analyse chaque XML et compte les lignes."""
    ns = {"m": NS}
    with zipfile.ZipFile(SORTIE) as archive:
        assert archive.testzip() is None
        for nom in archive.namelist():
            ET.fromstring(archive.read(nom))
        classeur = ET.fromstring(archive.read("xl/workbook.xml"))
        noms = [s.get("name") for s in classeur.find("m:sheets", ns)]
        bilan = []
        for i, nom in enumerate(noms, start=1):
            racine = ET.fromstring(archive.read(f"xl/worksheets/sheet{i}.xml"))
            lignes = racine.findall("m:sheetData/m:row", ns)
            bilan.append((nom, len(lignes) - 1))
    return bilan


if __name__ == "__main__":
    total = generer()
    for nom, nb in relire():
        print(f"{nom:32s} {nb:3d} lignes")
    print(f"Total socle estimé : {total}/26")
    print(f"Écrit : {SORTIE}")
    sys.exit(0)
