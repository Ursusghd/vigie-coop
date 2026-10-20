# VIGIE-Coop : état au 21/10/2026 (présentation orale)

Base : branche `integration/sprint1`, commit `baa680f`. Détail : `docs/dossier-technique/ECARTS.md`, backlog : `docs/backlog/VIGIE-Coop_backlog.xlsx`.

## Fait depuis la reprise
- **Sprint 1** : scripts de prérequis et de démarrage Windows/Linux (S01) ; contrat OpenAPI de l'API 4737 (S05) ; CI GitHub Actions, `cargo test` + typage (S09) ; README des données (S08) ; canevas d'import et CSV d'exemple (S06) ; justification écrite du chiffrement (S04) ; dossier technique (S12) ; couleurs du desktop issues des jetons ; démarrage sans données fictives.
- **Sprint 2** : installateur Windows construit par la CI (A09) ; authentification et rôles vérifiés côté Rust, PBKDF2 (S03) ; journal d'audit en ajout seul, chaîné par SHA-256 (S11) ; rattachement réseau/Coopec/agence de chaque action (A05).
- **Tests** : 122 tests Rust (2 ignorés par défaut), CI verte sur `integration/sprint1`.

## Indice de maturité estimé (socle S01–S13, sur 26)
- **Avant : 13/26** (diagnostic d'entrée). **Après : entre 15 et 19/26** selon la sévérité du jury : 19 si S04 (justification écrite sans mesure technique), S05, S08 et S09 sont acceptées telles quelles, 15 sinon. Annoncer la fourchette, pas le haut seul.
- Conformes (2) : S03, S05, S08, S09, S10, S11. Partielles (1) : S01, S02, S04, S06, S07, S12, S13.

## Trois démonstrations
1. **Connexion avec rôles** : front officer puis agent de conformité ; montrer qu'un rôle insuffisant est refusé par le backend, le blocage après 5 échecs, le verrou d'écran.
2. **Journal d'audit** : faire une décision et un export PDF, ouvrir « Journal d'audit », lancer la vérification d'intégrité (chaîne SHA-256 intacte). La colonne « Origine » (agence, Coopec, réseau, A05) n'existe qu'à partir du commit `baa680f` : elle n'est **pas** dans l'installateur partagé aux testeurs le 20/10 (`af72cdf`).
3. **Installateur** : `.exe` produit par GitHub Actions, installation sans droits administrateur, premier lancement.

## Limites à annoncer honnêtement
- L'alerte MEDJI (`al-011`) est **scénarisée** (`desktop/src/data/mock.ts`) ; le cas réellement calculé est KOUASSI.
- Import réel branché sur le profilage et les règles locales (fait dans la nuit, commit de fusion S06, pas dans l'installateur partagé) : importer `docs/exemples/medji_comptes.csv` puis `medji_transactions.csv` fait produire au moteur 6 alertes « cumul journalier » pour MEDJI. L'alerte `al-011` de la file reste, elle, scénarisée.
- Aucun chiffrement : bases SQLite en clair, API mobile en HTTP. Fait dans la nuit du 20 au 21/10 (commit `64e3cb7`, pas dans l'installateur partagé) : écoute sur `127.0.0.1` par défaut (`VIGIE_API_RESEAU=1` pour le mobile), jeton comparé en temps constant et renouvelable, réponses `no-store`.
- Mot de passe de démonstration dans le code mobile ; ré-authentification mobile vérifiée côté téléphone.
- Installateur non signé (avertissement SmartScreen), pas de Release versionnée, pas d'APK ; pas encore testé sur poste vierge.
- 9 règles du catalogue sur 54 implémentées ; références légales non relues par un juriste.
- Architecture : A03 (workflow) et A04 (données réparties) absentes ; deux rôles seulement (A02).

## Trois prochaines priorités
1. **Démo réelle** (S06, S13) : import branché sur le profilage, alerte MEDJI produite par les moteurs.
2. **Sécurité** (S04, S02) : API en boucle locale par défaut et jeton en temps constant, puis TLS et chiffrement des bases.
3. **Livraison** (S01, A09) : test sur poste vierge, Release GitHub v0.1.0 avec l'installateur, version de Rust épinglée.
