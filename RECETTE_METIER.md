# VIGIE-Coop — Modifications métier et recette du lot 1

**13 décembre 2026 · Base de travail `e20a3ef` · Modifications locales non publiées**

Ce document couvre le premier lot de la [feuille de route](ROADMAP.md). Une case cochée correspond à un contrôle exécuté. Les autres cases servent à la recette sur la version candidate. Utiliser uniquement une copie de bases fictives. Aucun déploiement sur la centrale, aucune modification de ses données et aucune publication de paquet n’ont été effectués.

## 1. Bilan des vérifications

| Contrôle exécuté sous macOS | Résultat | Portée |
|---|---|---|
| [Tests desktop](desktop/tests/metier.test.cjs) | 3 réussis | Données de test, services et écran simulés |
| [File du téléphone](mobile/tests/attente.test.cjs) | 6 réussis | Session, stockage et serveur simulés |
| [Soldes](mobile/tests/soldes.test.cjs) | 3 réussis | Calcul commun aux deux interfaces |
| [Requêtes de profilage](scripts/test-profilage-sql.py) | 2 réussies | SQLite en mémoire, historique, retrait, rétablissement, préparation de six lectures et annulation de transaction |
| [Contrôle indépendant MEDJI](scripts/verifier-medji.py) | 10 contrôles réussis | Calcul de référence sur le CSV |
| [Robot PPE](robot-ppe/tests_extraction.py) | 31 tests réussis | Suite d’extraction préexistante |
| Compilations TypeScript et Vite | Desktop et mobile réussis | Interfaces web uniquement. Le double import a été corrigé dans le lot A4/A5 |
| Backend Tauri | Réussi | Suite Rust exécutée hors ligne, dont le test MEDJI. Voir [le bilan complémentaire](RECETTE_A4_A5.md) |

**Décision de livraison** — Valider encore le paquet installé et le parcours croisé sur les deux appareils.

## 2. Rejouer les tests

Depuis la racine, avec Node 22, npm, Python 3 et les [prérequis Tauri](README.md). Sur une copie neuve, lancer une fois `(cd desktop && npm ci)` et `(cd mobile && npm ci)`. Conserver les sorties avec le commit et la date.

```bash
git rev-parse HEAD
git status --short
(cd desktop && npm run build)
(cd mobile && npm run build)
node --test desktop/tests/*.test.cjs mobile/tests/*.test.cjs
python3 scripts/test-profilage-sql.py -v
python3 scripts/verifier-medji.py
(cd robot-ppe && python3 -B -m unittest -v tests_extraction)
(cd desktop/src-tauri && cargo test --locked annulation_rejeu_et_retablissement_medji)
(cd desktop/src-tauri && cargo test --locked)
git diff --check
```

- [x] Contrôler que les deux interfaces compilent et que les 12 tests JavaScript et 2 tests SQLite réussissent.
- [x] Ajouter les suites JavaScript et SQLite à la [CI](.github/workflows/ci.yml) et actualiser le [guide des tests](docs/TESTS.md).
- [x] Le test Rust MEDJI est passé dans la suite complète. Voir le bilan du lot A4/A5.
- [ ] Vérifier les résultats GitHub Actions sur le prochain commit publié par l’équipe.

## 3. Poste local — Tableau de bord et rapports

**Modifications.** Le [tableau de bord](desktop/src/views/conformite/tableau-bord.ts) lit les correspondances, profils, règles, rapprochements et sources du poste. Les chiffres et délais fixes ont été retirés. Les modules indisponibles indiquent un état inconnu et les autres restent consultables. Le [rapport](desktop/src/views/conformite/rapports.ts) affiche les indicateurs calculés et les décisions nominatives à l’écran. Le bouton génère un CSV agrégé au lieu de se limiter à un changement de libellé.

[Navigation](desktop/src/main.ts) et [commande Tauri](desktop/src-tauri/src/lib.rs) distinguent les écrans locaux scénarisés des fonctions alimentées par le moteur. Le mode central garde ses propres écrans métier. Les parcours locaux scénarisés sont identifiés dans le menu. Lorsque la démo est désactivée, leur accès local est bloqué. Un agent de caisse a alors besoin du compte central pour traiter des dossiers.

- [ ] **LOC-01** Ouvrir le poste avec un compte conformité. Comparer chaque compteur à son module. Une sanction décidée doit quitter la liste des attentes. Les PPE sont comptées séparément.
- [ ] **LOC-02** Actualiser après une décision et un import. Vérifier que le tableau de bord reflète les changements et que les liens ouvrent les bons modules.
- [ ] **LOC-03** Ouvrir Rapports. Comparer les indicateurs au tableau de bord, puis ouvrir le fichier CSV téléchargé. Vérifier date UTC, 11 indicateurs et absence de noms, de motifs et de pièces. Tester le téléchargement dans la WebView du paquet installé.
- [ ] **LOC-04** Démarrer une installation isolée sur une base neuve avec `VIGIE_DONNEES_DEMO=0`. Vérifier l’absence des menus d’exemple et l’absence de faux compteurs à zéro en cas d’erreur. Désactiver l’amorçage ne purge pas une ancienne base.
- [ ] **LOC-05** Répéter avec une base de démonstration distincte. Contrôler les libellés « démo » et les données de démonstration éventuellement chargées dans les moteurs.

## 4. Import bancaire — Rejeu, correction et annulation

**Modifications.** La [passerelle](desktop/src-tauri/src/passerelle_profilage.rs) utilise la dernière ligne acceptée d’une référence. Le [profilage](desktop/src-tauri/src/profilage.rs) passe au schéma local 5 et ajoute le marqueur `hors_profil` ainsi que la vue `profil_operations_actives`. Les calculs individuels et consolidés, les flux et les règles locales utilisent les opérations actives. L’écriture et le recalcul des profils partagent une transaction SQLite. Si l’historique de référence disparaît, le profil revient en construction.

Le [résultat Rust](desktop/src-tauri/src/network.rs), le [contrat frontend](desktop/src/import-api.ts), [l’écran d’import](desktop/src/views/conformite/imports.ts) et le journal indiquent les opérations retirées. Les alertes et décisions historiques sont conservées. Les alertes directement liées à une opération retirée portent une mention lors de la lecture. Les alertes de cumul et de règles déjà créées restent à examiner par un agent. Voir le [canevas mis à jour](docs/IMPORT_CORE_BANKING.md).

| Étape sur une base de test vide | Résultat attendu |
|---|---|
| Importer [le compte MEDJI](docs/exemples/medji_comptes.csv) | Un compte CF-914900 |
| Importer [les opérations](docs/exemples/medji_transactions.csv) | 25 opérations, 6 alertes de profil, cumul du 18 septembre de 1 595 000 FCFA |
| Réimporter le même lot | 25 opérations, aucune nouvelle alerte de profil |
| Importer [l’annulation fournie](docs/exemples/medji_annulation.csv) | VCF-MDJ-0025 retirée du calcul, 24 opérations actives, cumul de 1 365 000 FCFA |
| Rejouer l’annulation | Aucune opération supplémentaire retirée, 24 actives |
| Réimporter le lot d’origine | 25 actives, cumul initial rétabli, aucune duplication des alertes existantes |

- [ ] **IMP-01** Exécuter le tableau et conserver les bilans d’import et la fiche profil après chaque étape.
- [ ] **IMP-02** Redémarrer après l’annulation. Vérifier que le retrait et les décisions historiques persistent, puis rétablir le lot.
- [ ] **IMP-03** Tester les deux ordres d’une référence active et annulée dans un même lot. Vérifier que la dernière ligne acceptée est appliquée.
- [ ] **IMP-04** Sur une copie de la version précédente, vérifier l’ouverture, les anciennes alertes et le second démarrage. Pour les annulations antérieures à la migration, rejouer les fichiers d’annulation.
- [ ] **IMP-05** Tester les [quatre lignes invalides](docs/exemples/transactions_avec_erreurs.csv). Attendre quatre rejets motivés, aucun ajout au profil.

**Limite.** La base réseau, le profilage et les règles locales sont des bases distinctes. Une erreur après validation réseau peut demander de rejouer le lot. Avant la première ouverture, sauvegarder le jeu de bases poste fermé. Pour revenir à l’ancienne version, restaurer également sa sauvegarde compatible. Un ancien moteur ignorerait le nouveau marqueur.

## 5. Centrale — Suivi des dossiers et décisions

**Modifications.** Le [tableau central et la file des alertes](desktop/src/views/central/alertes.ts) actualisent les données et affichent les échéances. Les alertes à prendre en charge passent en premier, puis la gravité, l’échéance et la date de réception. Le tableau se rafraîchit toutes les 20 secondes et à la demande. Les [dossiers desktop](desktop/src/views/central/dossiers.ts) et [mobiles](mobile/src/dossiers.ts) distinguent une écriture confirmée d’une relecture impossible et limitent les doubles envois. Les contrôles de verrouillage et d’unicité déjà présents en base restent nécessaires.

- [ ] **CEN-01** Avec deux comptes de recette, enregistrer sur téléphone, transmettre, ouvrir sur poste, renvoyer avec motif, corriger puis valider. Vérifier auteur, motif, statut, visibilité et journal à chaque étape.
- [ ] **CEN-02** Ouvrir le même dossier transmis dans deux sessions autorisées. Valider simultanément. Attendre une seule décision acceptée et un seul compte créé. Relire après reconnexion.
- [ ] **CEN-03** Prendre une disposition avec double clic. Vérifier qu’une seule action est inscrite et que le tableau reflète la prise en charge.
- [ ] **CEN-04** Simuler une panne de lecture après une écriture confirmée. Vérifier le message de confirmation, revenir à la liste puis contrôler l’état avant toute nouvelle tentative.
- [ ] **CEN-05** Couper puis rétablir la connexion. Vérifier la disparition des messages d’erreur après une lecture réussie même si les données sont identiques.

## 6. Téléphone — File hors ligne

**Modifications.** La [file](mobile/src/attente.ts) enregistre ensemble la saisie et la demande de transmission. Un refus métier de la saisie supprime la transmission dépendante. Un changement de compte suspend l’envoi de la file précédente. Le [client central](mobile/src/central.ts) associe les actes différés à leur auteur. Les décisions de conformité restent en ligne.

- [ ] **MOB-01** Ouvrir un dossier puis passer hors ligne. Enregistrer et transmettre. Rétablir Internet et vérifier la sauvegarde avant transmission, une seule fois.
- [ ] **MOB-02** Faire refuser la saisie en recette. Vérifier que le dossier précédent n’est pas transmis et que les autres dossiers restent traités.
- [ ] **MOB-03** En file d’attente, passer du compte A au compte B. Vérifier que B ne transmet pas les actes de A. Revenir sur A et vérifier la reprise.
- [ ] **MOB-04** Simuler un stockage plein. Vérifier que l’écran signale la non-sauvegarde et conserve la saisie visible.
- [ ] **MOB-05** Couper le réseau après une sauvegarde en ligne, avant confirmation de transmission. Relire le dossier au retour du réseau. Une transmission incertaine ne doit pas être répétée à l’aveugle.

**Limite.** La file utilise toujours le stockage local du téléphone. La correction n’ajoute ni coffre chiffré ni garantie d’envoi unique entre plusieurs appareils.

## 7. Soldes consolidés de la fiche centrale

Le [calcul partagé](shared/soldes.ts) alimente la [fiche desktop](desktop/src/views/central/clients.ts), la [fiche mobile](mobile/src/clients.ts) et le montant XOF de la [fiche d’analyse](desktop/src/views/central/instruction.ts). La fiche centrale temporaire est retirée des listes utilisées par les formulaires lors du changement de session.

**Convention proposée à valider avec la conformité** — Total comptable par devise, hors comptes clos, comptes bloqués et dormants inclus. Un même numéro strictement identique compte une fois. Les incohérences empêchent le calcul. Le périmètre couvre les comptes déjà rattachés à une fiche centrale. Il ne prouve pas une fusion entre plusieurs institutions.

- [ ] **SOL-01** Tester 900 XOF, −50 XOF, un doublon identique de 900 XOF, un compte clos de 60 XOF et un compte bloqué de 4 EUR. Attendre 850 FCFA et 4 EUR séparément. La fiche d’analyse reprend 850 FCFA.
- [ ] **SOL-02** Fournir deux soldes différents pour le même numéro. Attendre une alerte de cohérence et aucun total trompeur.
- [ ] **SOL-03** Tester une personne morale. Vérifier RCCM, forme juridique et bénéficiaires disponibles. La refonte du formulaire d’inscription des personnes morales reste hors de cette livraison.
- [ ] **SOL-04** Préparer une fiche centrale puis changer de session. Vérifier que ses données ne sont plus proposées dans les écrans d’exemple.

## 8. Procès-verbal de vérification

| ID | Version / appareil | Observé | Réussi, échec ou bloqué | Preuve anonymisée | Responsable / retest |
|---|---|---|---|---|---|
| IMP-01 | | | | | |
| CEN-01 | | | | | |
| MOB-01 | | | | | |
| SOL-01 | | | | | |

Les écrans locaux d’exemple restent des simulations. Les ouvertures et décisions partagées doivent être démontrées en mode central. Restent également à vérifier la reprise sur matériel réel, les actes simultanés côté serveur, les installateurs et l’isolation multi-réseaux. Aucun résultat de ces essais n’est présumé.
