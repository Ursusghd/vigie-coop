> Avancement complémentaire et vérifications restantes dans [RECETTE_A4_A5.md](RECETTE_A4_A5.md).

# VIGIE-Coop — Feuille de route et plan de recette

**Édition du 13 décembre 2026 · Code examiné au commit `e20a3ef` · Finale CIF à Lomé**

Commencer par le tableau de décision, puis exécuter les fiches dans l’ordre. Pour la revue du lundi, la meilleure preuve est un parcours que le jury peut refaire sur la version livrée. Le guide du jury, pages 3 à 7, donne le calendrier, le barème et les trois observations propres à VIGIE-Coop.

## Lundi 14 décembre — Objectif 10/10 sur la grille technique

**Priorité immédiate** — Faire constater les six critères au jury du lundi. Une preuve manquante reste ouverte même si le code existe. La revue de 11h15 à 13h00 est partagée avec deux autres équipes. Le guide ne fixe pas la durée individuelle du lundi. Les 10 minutes de pitch concernent mardi.

### Tableau de bord à remplir pendant la répétition

Reporter une note entière de 0 à 10 après une démonstration sans assistance. Inscrire 0 si rien n’a été montré. Les critères de réussite ci-dessous sont des objectifs internes. Le jury reste seul juge de la note.

| Critère | Points sur 100 | Ce que le juré doit pouvoir vérifier | Preuve manquante à traiter en premier | Note /10 |
|---|---:|---|---|---|
| A1 Robustesse | 20 | Import réel, calcul, décision et relecture, puis erreurs et rejeu | Six alertes MEDJI, aucun doublon, quatre rejets motivés | — |
| A2 Sécurité | 15 | MFA, refus par rôle, protection des données et trace nominative | Prouver séparément le chiffrement du stockage et du transport sur le matériel présenté | — |
| A3 Intégration | 20 | Installation reproductible, OpenAPI, import SI et plusieurs réseaux | Deux réseaux isolés avec identifiants locaux identiques. Plusieurs agences d’une caisse ne prouvent pas cette isolation | — |
| A4 Conformité | 20 | Explication chiffrée, règle sourcée, séparation des tâches et contrôle humain | Montrer la revue d’un homonyme, une décision motivée et les erreurs de classification mesurées | — |
| A5 Conditions des SFD | 10 | Parcours en réseau dégradé, temps mesurés, ergonomie et charte | Chronométrer la même action connecté, hors ligne et après reprise | — |
| A6 Tests et documentation | 15 | Tests exécutables, documentation exacte et maîtrise du code | Relancer un test devant le jury, montrer son assertion puis le code concerné | — |

**Calcul sur 100** — 2 × A1 + 1,5 × A2 + 2 × A3 + 2 × A4 + A5 + 1,5 × A6. Pour obtenir 100, chaque critère doit atteindre 10. La note technique représente 40 % de la finale.

### Ce soir — ordre conseillé pour l’équipe

| Responsable proposé | Travail en parallèle | À remettre au capitaine |
|---|---|---|
| Moteur et données | DEM-01 à DEM-03, SAN-01, PPE-01, MET-01 | Deux identités, un homonyme, calcul MEDJI et matrice de confusion vérifiée |
| Backend et sécurité | SEC-01/02, CEN-01, API-01, IMP-01 | Un refus par rôle, une trace, les réponses HTTP et le périmètre de chiffrement |
| Installation et qualité | ENV-01 à REL-03, CI-01, MOB-01 | Paquet installé à neuf, machine de repli, rapport de tests et mesures de latence |
| Responsable démo | ALT-01, DATA-01, répétition et inventaire des limites | Accès de recette, ordre des écrans, liens vers les preuves et vidéo de repli |

- [ ] **Avant toute évolution** — Identifier une version de repli et sauvegarder les données de recette. Confirmer les responsables et tester les comptes MFA sur le matériel du passage.
- [ ] **Avant de clore la soirée** — Réunir les quatre lots, exécuter le parcours sans réinitialisation cachée, puis le rejouer après restauration. Marquer en rouge tout écart entre discours et résultat.
- [ ] **Demain à l’installation** — Vérifier projection, alimentation, téléphone, réseau, heure des appareils et connexion de chaque rôle. Ouvrir localement les preuves sans dépendre de GitHub.
- [ ] **Avant 11h15** — Refaire la démonstration sur la version retenue. Inscrire les six notes internes et désigner la personne qui répond sur chaque réserve.

### Déroulé technique modulable devant le jury

1. **Installer et identifier la version** — Montrer le paquet, le commit et la preuve d’installation propre. Ouvrir le poste et la centrale en annonçant leur rôle respectif.
2. **Démontrer les droits** — Transmettre un dossier en agence, faire constater le refus d’auto-validation, puis ouvrir la session conformité avec MFA et relire le journal.
3. **Faire entrer les données** — Montrer le contrat OpenAPI, HTTP 200 puis 401 et l’import bancaire. Expliquer la séparation des réseaux avec les résultats du test IMP-01.
4. **Expliquer une décision** — Rapprocher deux identités, garder l’homonyme séparé, importer MEDJI, expliquer le cumul et rejouer le lot. Présenter les faux positifs sur un jeu étiqueté distinct. Montrer la règle sourcée et la décision humaine.
5. **Provoquer une erreur contrôlée** — Importer les quatre lignes invalides, couper la connexion, poursuivre une tâche locale et vérifier l’état après reconnexion. Donner les temps observés.
6. **Donner une preuve reproductible** — Relancer le test MEDJI ciblé du §1. Ouvrir [l’assertion Rust](desktop/src-tauri/src/passerelle_profilage.rs) puis [le jeu de données](docs/exemples/medji_transactions.csv). Terminer par les limites et leurs correctifs.

**Cas de faux positif à instruire** — Dans la [caisse fictive](docs/exemples/caisse_fictive/LISEZ-MOI.txt), retrouver le dépôt de 640 000 FCFA de Sylvain HOUNTONDJI du 13 novembre 2026 à 10h19. Vérifier le sens de l’opération dans la source et la justification liée à la récolte. Faire motiver le classement par l’agent. Ce cas illustre la revue humaine. Il ne mesure pas le taux global.

### État des vérifications locales du 13 décembre

- [x] Prérequis macOS contrôlés. Neuf vérifications positives, aucun prérequis obligatoire manquant.
- [x] Extraction PPE vérifiée avec 31 tests Python réussis.
- [x] Calcul de référence MEDJI vérifié indépendamment avec `python3 scripts/verifier-medji.py`. Dix contrôles du CSV réussis, dont sept dépôts, zéro dépassement individuel et six cumuls au-dessus de 365 000 FCFA. Le test du moteur reste distinct.
- [x] Contrôles TypeScript desktop et mobile réussis. Compilation de l’interface desktop réussie avec 77 modules transformés. Le paquet installable Tauri reste à vérifier.
- [ ] Confirmer la compilation mobile complète et les tests Rust. Au dernier contrôle, les téléchargements de dépendances étaient encore en cours. Relever le résultat final des commandes du §1 avant de cocher.
- [ ] Exécuter `python3 scripts/verifier-api-locale.py` sur le poste démarré. Le script a été testé sur réponses simulées et poste indisponible. La vérification réelle reste ouverte.
- [ ] Vérifier le rapport GitHub Actions de la version livrée. L’accès par le connecteur a renvoyé HTTP 404 pour e20a3ef. Conserver les sorties de tests locales en complément.

**Choix de périmètre pour lundi** — Traiter en priorité les échecs des six critères. Les nouvelles routes de la section 8 peuvent attendre le pilote. Le guide prévoit explicitement un import ou un connecteur. Une nouvelle route ne compense ni une installation non reproductible ni une séparation des réseaux non démontrée.

## Calendrier de la finale

| Quand | Décision à prendre | Preuves minimales proposées |
|---|---|---|
| Dimanche 13, préparation | Quelle version présenter ? | Installation à neuf, résultats des tests, jeux fictifs, scénario de secours |
| Lundi 14, 08h00–09h00 | La préproduction est-elle accessible ? | Connexion avec chaque rôle, téléphone et poste prêts, données initiales vérifiées |
| Lundi 14, 11h15–13h00 | Revue filtrage, créneau partagé entre trois équipes | Identité, profil, faux positifs, sécurité, API, import et tests en direct |
| Lundi après la revue | Quelles réserves lever avant le gel ? | Liste des remarques, corrections ciblées, tests de régression et version de repli |
| Mardi 15, 08h00–08h30 | Dépôt et gel à 08h30 | Version identifiée, livrables et vidéo vérifiés |
| Mardi 15, 08h30–09h30 | Répétition sur la version gelée | Chronométrage, projection, accès, procédure de reprise |
| Mardi 15, 10h15–12h00 | Pitch selon l’ordre tiré au sort | 10 minutes maximum de présentation et démo, puis 8 minutes de questions |

## 0. Suivi et règles de décision

**P0** désigne les vérifications à faire avant le passage. **P1** regroupe les améliorations à intégrer si elles sont validées avant le gel. **P2** prépare la caisse pilote. Ces priorités sont proposées à l’équipe. Une case ouverte peut désigner une fonctionnalité existante dont la preuve reste à produire.

- [ ] Nommer les responsables de la livraison, du moteur, de la sécurité, du mobile, des données et du pitch. Désigner un second opérateur pour la démo.
- [ ] Relever le commit, les versions des clients, les migrations appliquées, les règles actives et le mode utilisé pour chaque essai (local, central ou démo).
- [ ] Utiliser exclusivement des données fictives, des comptes dédiés et une base isolée. Conserver un état initial restaurable avant les essais.
- [ ] Ouvrir une ligne de suivi par échec. Corriger, rejouer le cas puis son parcours complet. Cocher uniquement après comparaison avec le résultat attendu.
- [ ] Suspendre le parcours concerné en cas de perte de données, fuite entre rôles ou caisses, résultat erroné ou blocage reproductible. Revenir à la version validée et signaler la limite si elle persiste.
- [ ] Archiver les preuves datées hors du dépôt public, sans secrets, codes MFA ni données personnelles. Associer chaque capture ou rapport au commit testé.

| ID du test | Responsable | Version et environnement | Attendu | Observé | Statut | Preuve ou anomalie | Retest |
|---|---|---|---|---|---|---|---|
| PY-01 | Recette | e20a3ef, macOS, 13/12 | Suite extraction sans échec | 31 tests réussis | OK | Commande §1, sortie OK | Rejouer au gel |
| DEM-01 | À attribuer | À renseigner | Deux fiches rapprochées après contrôle | — | À tester | — | — |

Statuts possibles : à tester, réussi, échoué, bloqué, hors périmètre justifié. Pour un défaut, noter les données initiales, les étapes exactes, la fréquence, la gravité, le correctif et l’auteur du retest.

## 1. P0 — Installer et exécuter les tests automatisés · A1, A3, A6

Depuis la racine du dépôt, suivre les [prérequis](README.md) et la [CI](.github/workflows/ci.yml). Exécuter chaque ligne séparément et conserver les sorties. Les commandes npm ci réinstallent les dépendances du dossier ciblé. Utiliser une copie de travail de recette.

```bash
git rev-parse HEAD
git status --short
bash scripts/verifier-prerequis.sh
(cd desktop && npm ci && npx tsc --noEmit && npm run build)
(cd mobile && npm ci && npx tsc --noEmit && npm run build)
(cd desktop/src-tauri && cargo test --locked)
(cd desktop/src-tauri && cargo test --locked import_medji_produit_une_alerte_de_profil_par_le_moteur)
(cd robot-ppe && python3 -B -m unittest -v tests_extraction)
```

- [ ] **ENV-01** Sur un poste propre, suivre uniquement le README. Sous Windows utiliser `scripts/verifier-prerequis.ps1`. Documenter tout composant installé manuellement.
- [ ] **WEB-01** Vérifier le code de sortie 0 pour chaque compilation et contrôle TypeScript. Ouvrir les deux interfaces et vérifier les erreurs au démarrage.
- [ ] **RS-01** Consigner les totaux Rust réussis, échoués et ignorés. Vérifier que le filtre MEDJI exécute bien un test. Examiner chaque test ignoré et ses prérequis avant de le relancer séparément.
- [x] **PY-01** Exécuter les tests d’extraction PPE. 31 réussites le 13/12 sur le commit examiné. Ce résultat ne couvre ni la collecte en ligne ni l’écriture centrale.
- [ ] **CI-01** Vérifier les exécutions CI du commit candidat, expliquer tout écart local/CI et actualiser [TESTS.md](docs/TESTS.md).
- [ ] **REL-01** Installer le paquet Windows sur une machine sans environnement de développement. Vérifier premier lancement, fermeture, redémarrage et persistance. Répéter avec le paquet Linux et l’APK si présentés.
- [ ] **REL-02** Tester la mise à niveau sur une copie de données fictives puis le retour à la version de repli avec sa sauvegarde compatible. Comparer comptes, dossiers, décisions et journal avant/après.
- [ ] **REL-03** Démarrer une seconde instance de test avec le port 4737 occupé. Vérifier le diagnostic, le maintien des fonctions locales et la reconnexion après libération du port.

## 2. P0 — Démontrer les trois attentes de la page 7 · A1, A4, B1, B3

### DEM-01 · Résolution d’identité

- [ ] Préparer deux fiches fictives de la même personne dans deux caisses, un homonyme distinct et un dossier ambigu. Fixer les résultats attendus avant calcul.
- [ ] Rechercher les correspondances avec variantes de nom, accents, ordre des prénoms et exemples fon ou yoruba. Montrer les éléments concordants et contradictoires.
- [ ] Vérifier qu’un doute déclenche une revue humaine. Accepter le bon lien, refuser l’homonyme et relire les décisions après redémarrage.
- [ ] Calculer manuellement le solde consolidé. Comparer à l’écran, vérifier l’absence de double comptage et l’origine de chaque compte.
- [ ] Contrôler auteur, date, motif et droits de consultation dans le journal. Conserver les captures avant et après validation.

### DEM-02 · Profil comportemental et seuil fixe

Utiliser une base vide et les [fichiers MEDJI](docs/exemples/). Les chiffres attendus viennent du [canevas §6.1](docs/IMPORT_CORE_BANKING.md) et du [test Rust](desktop/src-tauri/src/passerelle_profilage.rs).

- [ ] Importer `medji_comptes.csv`. Attendre un compte créé, CF-914900, sans alerte de profil.
- [ ] Importer `medji_transactions.csv`. Attendre 25 opérations transmises, aucune écartée et six alertes de profil. Compter les règles locales séparément.
- [ ] Ouvrir le profil MEDJI. Vérifier le seuil de 365 000 FCFA, le cumul de 425 000 au deuxième dépôt et 1 595 000 au septième le 18/09/2026.
- [ ] Comparer les sept dépôts à un seuil fixe par opération de 365 000 FCFA. Aucun dépassement individuel, six dépassements cumulés. Expliquer la différence entre cumul et montant unitaire.
- [ ] Comparer également une même opération chez deux clients aux historiques différents, avec une règle fixe identique. Isoler ainsi l’effet du profil.
- [ ] Rejouer le lot. Attendre zéro nouvelle alerte, 25 opérations au total et aucun doublon. Distinguer ce calcul de l’alerte scénarisée concernant des mandataires.
- [ ] Tester historique insuffisant, montants identiques (IQR nul), valeur extrême, changement de mois et opération annulée. Documenter les règles désactivées et les écarts de recalcul.

### DEM-03 · Faux positifs et prise en main

- [ ] Constituer un lot fictif indépendant, étiqueté avant exécution par un référent métier. Inclure opérations normales atypiques, cas suspects et fractionnement. Séparer les données de réglage et d’évaluation.
- [ ] Fixer la même unité de comparaison pour les deux méthodes, par exemple client et journée. Regrouper les six alertes MEDJI si l’unité retenue est la journée.
- [ ] Rejouer seuil fixe et profilage sur le même lot et la même période. Décrire le seuil choisi et conserver les résultats bruts.
- [ ] Renseigner le tableau. VP = cas suspect signalé, FP = cas normal signalé, VN = cas normal non signalé, FN = cas suspect manqué. Indiquer « non calculable » si le dénominateur vaut zéro.
- [ ] Faire traiter une alerte par un agent sans aide. Mesurer durée, erreurs, retours et compréhension du motif. Comparer à une procédure de référence chronométrée.
- [ ] Présenter l’effectif et les limites du jeu fictif. Ne pas extrapoler les économies ni promettre une baisse si les résultats ne la démontrent pas.

| Méthode | VP | FP | VN | FN | Taux de faux positifs FP/(FP+VN) | Précision VP/(VP+FP) | Rappel VP/(VP+FN) | Temps médian |
|---|---|---|---|---|---|---|---|---|
| Seuil fixe | — | — | — | — | — | — | — | — |
| Profilage | — | — | — | — | — | — | — | — |

## 3. P0 — API locale et raccordement bancaire · A3

Le poste expose deux routes de lecture décrites dans [OpenAPI](docs/openapi.yaml) et [API.md](docs/API.md). La centrale utilise d’autres interfaces. Le guide accepte un import **ou** un connecteur SI. Le poids de 20 % concerne tout A3, installation et architecture multi-réseaux comprises.

### API-01 · Test local reproductible

**Démonstration courte** — Ouvrir l’application sur le poste de recette, puis exécuter [le contrôle local](scripts/verifier-api-locale.py) dans un terminal interactif avec `python3 scripts/verifier-api-locale.py`. Saisir le jeton à l’invite masquée. Attendre 200, 401, 401 et 200. Le script contrôle aussi le cache et le filtrage sans afficher les noms. Comparer le nombre obtenu aux sanctions en attente sur le poste.

**Vérification manuelle hors projection** — Les commandes suivantes affichent le contenu des réponses. Lancer le poste avec `(cd desktop && npm run tauri dev)` ou ouvrir le paquet installé. Dans un second terminal Bash, utiliser le jeton de recette du poste. Ne pas activer la trace du shell. La dernière commande transmet l’en-tête à curl par son entrée standard.

```bash
base=http://127.0.0.1:4737
curl -sS -i "$base/api/sante"
curl -sS -i "$base/api/sanctions"
curl -sS -i -H 'x-vigie-token: invalide' "$base/api/sanctions"
read -r -s -p 'Jeton de recette : ' jeton
printf '\n'
printf 'x-vigie-token: %s\n' "$jeton" | curl -sS -i -H @- "$base/api/sanctions"
unset jeton
```

- [ ] Vérifier dans l’ordre HTTP 200 avec `statut=ok` et `application=VIGIE-Coop`, 401, 401, puis 200 avec un tableau JSON. Comparer les champs au contrat.
- [ ] Préparer une sanction en attente, une déjà décidée et une PPE. Vérifier que seule la première apparaît. Traiter la première sur le poste et vérifier sa disparition au prochain appel.
- [ ] Tester sans correspondance en attente. Attendre 200 et un tableau vide. Vérifier que le mobile distingue ce cas d’un serveur indisponible.
- [ ] Renouveler le jeton depuis le poste de recette. Vérifier immédiatement ancien jeton refusé, nouveau accepté, trace sans valeur secrète et persistance après redémarrage.
- [ ] Tester route inconnue et méthode POST sur la route de lecture. Attendre respectivement 404 et 405, sans modification des données.
- [ ] Vérifier l’écoute sur 127.0.0.1 par défaut. Tester l’option `VIGIE_API_RESEAU=1` uniquement sur un réseau de recette isolé avec données fictives. Revenir ensuite au mode local.
- [ ] Tester la connexion depuis le vrai téléphone, y compris les restrictions navigateur HTTPS/HTTP. Vérifier le rafraîchissement après environ 20 secondes et la reprise après coupure.
- [ ] Valider le fichier OpenAPI dans un outil local, joindre exemples anonymisés, erreurs et procédure d’appairage. Vérifier la cohérence des références de lignes avec [api.rs](desktop/src-tauri/src/api.rs).

### IMP-01 · Import depuis le SI d’une caisse

- [ ] Sur une base propre, importer [11 comptes](docs/exemples/comptes.csv) puis [12 opérations](docs/exemples/transactions.csv). Rapprocher lignes lues, créations, mises à jour, rejets et statut de l’opération annulée.
- [ ] Importer [les quatre erreurs](docs/exemples/transactions_avec_erreurs.csv). Vérifier quatre rejets motivés aux lignes 2 à 5 pour montant négatif, texte, référence absente et date absente. Aucune écriture métier parasite.
- [ ] Tester un lot mêlant lignes valides et invalides, puis corriger les rejets et rejouer. Rapprocher les références sources, les montants et le journal du lot.
- [ ] Tester [Excel](docs/exemples/export_colonnes_libres.xlsx) et [JSON](docs/exemples/export_colonnes_libres.json), association des colonnes, aperçu, annulation et validation. Comparer les résultats au fichier d’origine.
- [ ] Tester une référence déjà reçue, un compte inconnu et une opération ensuite annulée. Vérifier les comptes créés automatiquement et signaler toute alerte de profil devenue obsolète.
- [ ] Préparer deux caisses portant un même numéro de compte local. Vérifier origine, isolation, droits et consolidation autorisée. Documenter ce qui reste à réaliser pour un second réseau.

## 4. P0 — Centrale, sécurité et mobilité · A1, A2, A5

La [centrale Supabase](central/README.md) est un environnement de test. Distinguer les droits de l’utilisateur central, la session locale Tauri et le jeton partagé du poste. Un test réussi dans un mode ne valide pas les deux autres.

### SEC-01 · Accès et séparation des tâches

- [ ] Préparer un agent de caisse, un agent conformité, un administrateur et un compte suspendu. Vérifier rôle, agence et état actif à la connexion.
- [ ] Tester mot de passe erroné, blocage temporaire, déverrouillage, inactivité et fermeture de session. Vérifier que l’écran et les opérations protégées se verrouillent ensemble.
- [ ] En central, vérifier enrôlement MFA, code invalide puis valide, renouvellement de session, déconnexion et perte d’accès après suspension. Vérifier le comportement d’une deuxième session.
- [ ] Exécuter [tests-roles.sql](central/tests-roles.sql) sur une copie isolée préparée selon le README central. Vérifier les profils et références attendus par le script. Lire chaque résultat, y compris le visiteur anonyme, et confirmer le rollback final.
- [ ] Vérifier que le front office peut enregistrer et transmettre un dossier mais ne peut pas le valider lui-même. Tester le refus côté serveur et l’absence de changement en base.
- [ ] Vérifier que l’administrateur gère les comptes dans son périmètre. Contrôler suspension, réactivation, réinitialisation MFA et traçabilité sur des comptes fictifs.
- [ ] Vérifier que les journaux enregistrent auteur issu de la session, action, cible, date, résultat et motif sans divulguer de secrets. Vérifier les droits de lecture et de modification.

### SEC-02 · Vérifier la promesse de chiffrement

**Point à résoudre avant le pitch.** La fiche du jury page 7 mentionne le stockage chiffré. Le [dossier sécurité](docs/SECURITE_CHIFFREMENT.md) et le [registre des écarts](docs/dossier-technique/ECARTS.md) décrivent des limites. Relever la protection réellement active sur le poste livré.

- [ ] Inventorier bases SQLite, données centrales, caches mobiles, jetons, sauvegardes et PDF. Pour chaque support, relever le mécanisme, la gestion des clés et la preuve vérifiable.
- [ ] Distinguer chiffrement du disque, chiffrement applicatif et transport. Indiquer « non vérifié » pour toute garantie sans preuve. Corriger les diapositives et le README en conséquence.
- [ ] Vérifier HTTPS pour la centrale. L’API locale utilise HTTP. Documenter le tunnel ou VPN s’il existe, sinon limiter la démonstration distante au réseau isolé avec données fictives.
- [ ] Vérifier permissions du fichier de jeton, contenu du stockage mobile après déconnexion, rapports d’erreurs, captures et artefacts livrés. Retirer les secrets de toute preuve partagée.

### CEN-01 · Parcours croisé entre poste et téléphone

- [ ] Documenter les routes réellement utilisées dans les clients [desktop](desktop/src-tauri/src/central.rs) et [mobile](mobile/src/central.ts). Relever méthode, rôle, paramètres, réponse et erreurs.
- [ ] Vérifier `/auth/v1/token`, les facteurs MFA et la lecture de `/rest/v1/vigie_profils`. Un compte inactif ne doit pas ouvrir de session métier.
- [ ] Créer ou ouvrir un dossier fictif incomplet. Enregistrer, compléter une pièce, transmettre, demander correction puis valider. Vérifier les transitions dans `vigie_dossiers` et l’historique sur les deux appareils.
- [ ] Ouvrir une alerte depuis `vigie_alertes`, la traiter via `/rest/v1/rpc/vigie_agir` et relire son état sur l’autre appareil. Comparer motif, auteur et heure.
- [ ] Faire traiter simultanément la même alerte par deux agents. Vérifier l’absence de double décision silencieuse et la gestion d’une vue obsolète.
- [ ] Couper la connexion pendant une écriture puis la rétablir. Relire le serveur avant nouvelle tentative. Vérifier absence de faux succès, de perte et de doublon.

### MOB-01 · Conditions d’une agence

- [ ] Tester sur téléphone physique la PWA et, si livré, l’APK. Vérifier installation, reprise après fermeture, petits écrans, rotation et mise à jour du cache.
- [ ] Couper Internet en gardant le réseau local, puis couper tout réseau. Consigner les écrans disponibles dans chaque cas, la fraîcheur des données et les opérations indisponibles.
- [ ] Vérifier qu’une donnée fictive locale ne prend pas silencieusement la place d’une donnée centrale après déconnexion. Afficher le mode et l’heure du dernier succès.
- [ ] Chronométrer démarrage, recherche, import, ouverture d’alerte et synchronisation en réseau normal puis faible. Relever matériel, volume, nombre d’essais, médiane et maximum.
- [ ] Faire vérifier lisibilité, contraste, couleurs, navigation clavier, saisie tactile et messages de reprise avec la [charte](docs/CHARTE_COULEURS.md).

## 5. P0 — Recette métier de bout en bout · A1, A4

- [ ] **DOS-01** Tester personne physique et personne morale, champs manquants, pièce expirée, doublon, correction et renouvellement. Vérifier le détail accessible au bon rôle et la conservation des pièces attendues.
- [ ] **SAN-01** Charger une liste de test contrôlée. Vérifier correspondance exacte, variante, homonyme et absence de correspondance. Afficher source, date, motif et décision humaine.
- [ ] **SAN-02** Tester l’actualisation ONU puis simuler une source indisponible ou un fichier invalide en recette. Conserver la dernière liste valide, signaler son âge et tracer l’échec.
- [ ] **PPE-01** Tester PPE directe, parenté ambiguë, conjoint et homonyme. Vérifier l’absence d’assimilation automatique à une sanction. Documenter les liens non couverts.
- [ ] **PPE-02** Exécuter [evaluation-ppe.sql](central/evaluation-ppe.sql) après préparation de la base. Comparer précision, rappel et F1 des deux règles. Garder ces mesures distinctes du profilage DEM-03.
- [ ] **PPE-03** Rejouer la collecte avec sources de test, dépôt central et seconde exécution. Contrôler dates, pays, provenance, doublons, source indisponible et options désactivées.
- [ ] **REG-01** Créer une règle locale, tester juste en dessous, à la limite et au-dessus du seuil, puis la désactiver. Vérifier version, périmètre, acteur et effet sur les nouvelles alertes.
- [ ] **RES-01** Suivre le [mode d’emploi de la caisse fictive](docs/exemples/caisse_fictive/LISEZ-MOI.txt). Relever les dix situations, le sens des flux, les montants, les comptes dormants et les liens inter-caisses. Distinguer un graphe affiché d’une détection calculée.
- [ ] **ALT-01** Parcourir tableau de bord, file priorisée, détail, fiche client, justification, classement ou escalade et historique. Rapprocher les compteurs avant et après décision.
- [ ] **IA-01** Contrôler l’aide locale et le journal de consultation.
- [ ] **PDF-01** Générer fiche d’analyse, rapport et projet de déclaration sur données fictives. Vérifier références, montants, accents, pagination, champs obligatoires et accès au fichier. Aucun envoi externe.
- [ ] **MET-01** Relier chaque règle montrée à sa source, date, version, périmètre et validation métier. Faire relire les références UMOA, BCEAO, CENTIF et la distinction entre indicateur interne et obligation par le référent compétent.
- [ ] **DATA-01** Pour chaque écran du pitch, modifier un dossier fictif puis le relire. Identifier les informations calculées, synchronisées, importées ou scénarisées. Étiqueter les simulations et retirer les affirmations non vérifiées.

## 6. P0 — Livrables, pitch et décision de gel

La grille A pèse 40 % et la grille B 60 %. L’égalité se départage sur la note A. Le jury note ce qui est effectivement montré. Utiliser cette matrice pour préparer la fiche de preuves.

| Critère | Poids dans sa grille | Preuve à présenter |
|---|---:|---|
| A1 Robustesse | 20 % | DEM-01/02, rejets, reprise et parcours ALT-01 |
| A2 Sécurité | 15 % | SEC-01/02, refus d’accès et journal |
| A3 Intégration | 20 % | REL-01, API-01, IMP-01 et limites multi-réseaux |
| A4 Conformité | 20 % | MET-01, SAN-01, PPE-01 et contrôle humain |
| A5 Conditions des SFD | 10 % | MOB-01, mesures et essai hors ligne |
| A6 Tests et documentation | 15 % | Rapport CI, scénarios rejouables, documentation à jour |
| B1 Pertinence | 25 % | Parcours et difficulté concrète d’un agent |
| B2 Impact régional | 25 % | DEM-03, coûts et adaptation aux cinq pays |
| B3 Maturité | 20 % | Démonstration en direct sur la préproduction gelée |
| B4 Innovation | 10 % | Comparaison contrôlée des profils et rapprochement inter-caisses |
| B5 Pérennité | 10 % | Responsable maintenance, calendrier et budget du pilote |
| B6 Pitch | 10 % | Chronométrage, réponses et relais entre intervenants |

- [ ] Mettre à jour [le pitch](README_PITCH_DEMO.md), le [dossier technique](docs/dossier-technique/README.md), le [registre des écarts](docs/dossier-technique/ECARTS.md) et le [backlog par module](docs/backlog/README.md). Réconcilier les états d’octobre avec le commit livré, y compris S01–S13 et A01–A10.
- [ ] Préparer les hypothèses de coût par agence et par réseau avec installation, matériel, hébergement, connectivité, formation et support. Distinguer coûts initiaux et récurrents.
- [ ] Préparer une fiche par pays pour Bénin, Burkina Faso, Mali, Sénégal et Togo. Préciser identifiants, sources, langues, modèles de déclaration et validations locales restantes.
- [ ] Répéter un format proposé de 9 min 30. Prévoir 1 min de problème, 2 min d’identité, 2 min 30 de profilage, 1 min 30 de traitement, 1 min de résultats, 1 min 30 de déploiement et conclusion.
- [ ] Simuler 8 minutes de questions sur données, faux positifs, sécurité, API, panne, coût, conformité et différences depuis la finale nationale.
- [ ] Enregistrer une vidéo courte de la même version, la lire sans Internet avec le matériel de projection. Répéter la consigne du guide en cas d’incident, une relance ou la vidéo.
- [ ] Après la revue du lundi, classer les réserves. Pour chaque correction retenue, conserver le cas avant/après et rejouer les parcours affectés.
- [ ] Avant 08h30 mardi, vérifier dépôt, commit, version des paquets, empreintes, comptes de test, rapports, documentation et sauvegarde de repli. Conserver les accès séparément des livrables.
- [ ] Après le gel, refaire sur la version déposée la connexion, DEM-01 à DEM-03, API-01 et l’ouverture du rapport. Vérifier alimentation, projection, téléphone, réseau et vidéo.
- [ ] Consigner la décision de présentation, son responsable, les réserves connues et les fonctions à exclure du discours.

## 7. P1 — Améliorations ciblées avant gel si la recette le permet

En cas de doute sur la stabilité, reporter au pilote et documenter la limite. Ne pas modifier la version gelée.

- [ ] Automatiser les essais HTTP de la section 3 et les intégrer à la CI. Couvrir 200, 401, filtrage, rotation et indisponibilité du stockage de test.
- [ ] Ajouter des tests d’interface pour connexion, import, décision, déconnexion et reconnexion. Vérifier les erreurs réseau et l’absence de données après changement d’utilisateur.
- [ ] Ajouter une collection de requêtes sans secrets et un contrat séparé des API centrales. Générer des exemples fictifs de réponses et vérifier leur conformité.
- [ ] Afficher clairement source des données, mode hors ligne, progression des traitements longs et date de dernière synchronisation. Tester avec un agent.
- [ ] Corriger en priorité les écarts démontrés sur annulation d’opération, IQR nul, propagation familiale ambiguë et justification des règles. Ajouter un test de non-régression par correction.
- [ ] Compléter les écrans encore simulés après DATA-01. Relier chaque compteur à sa source et valider la cohérence poste, mobile et exports.

## 8. P2 — Passage à une caisse pilote

Objectif proposé sur quatre semaines de préparation. Toute fonction P1 reportée conserve son responsable et son test. L’usage de données réelles dépend des validations de l’institution.

### Semaine 1 · Cadrage et gouvernance

- [ ] Choisir la caisse, le SI source, les utilisateurs, le périmètre, les volumes, le budget, les responsables et les critères d’arrêt. Définir les objectifs de disponibilité, temps de réponse, qualité et reprise.
- [ ] Choisir hébergement et répartition des données avec la CIF. Documenter la séparation réseau/agence, la conservation, les habilitations et les autorisations nécessaires.
- [ ] Cartographier identifiants, inscriptions, transactions, mandataires, bénéficiaires, corrections et annulations. Définir le système de référence et le traitement des conflits.
- [ ] Choisir avec le SFD entre import planifié et connecteur temps réel. Formaliser fréquence, accusés de réception, rapprochement comptable et reprise d’un lot interrompu.
- [ ] Vérifier droits d’utilisation des sources PPE, fréquence de mise à jour, juridictions, formulaires nationaux et validation juridique des règles.

### Semaine 2 · Sécurité et exploitation

- [ ] Mettre en œuvre le chiffrement retenu au repos et en transit. Tester restauration avec clés autorisées, rotation et indisponibilité des clés. Couvrir caches, exports et sauvegardes.
- [ ] Remplacer le jeton partagé par des accès révocables par appareil, avec expiration et stockage sécurisé. Tester perte d’un téléphone, révocation isolée et réappairage.
- [ ] Définir les rôles et circuits d’approbation par réseau. Désactiver les comptes de démonstration hors recette. Vérifier le cloisonnement avec deux réseaux et plusieurs agences.
- [ ] Automatiser sauvegardes et restauration. Simuler panne du poste et indisponibilité centrale. Mesurer durée de reprise et perte maximale de données par rapport aux objectifs.
- [ ] Mettre en place supervision, journalisation protégée, alertes d’échec des collectes, procédure d’incident, support et mises à jour versionnées.

### Semaine 3 · Intégration et montée en charge

Les routes ci-dessous sont des **propositions** à contractualiser si le connecteur temps réel est retenu. Elles ne sont pas exposées par l’API locale actuelle.

| Route envisagée | Test d’acceptation |
|---|---|
| POST /api/v1/clients | Création puis mise à jour, provenance et contrôle des doublons |
| POST /api/v1/transactions | Rejeu sans doublon, annulation, rejet motivé et rapprochement des totaux |
| POST /api/v1/screening | Correspondance, homonyme, date de liste et renvoi vers un agent |
| GET /api/v1/clients/{id}/risque | Facteurs explicables, date du calcul et accès limité au périmètre |
| GET /api/v1/clients/{id}/profil | Historique suffisant ou motif d’indisponibilité |
| GET /api/v1/alertes | Pagination stable, filtres, statut et séparation des agences |
| POST /api/v1/identites/rapprocher | Proposition revue par un humain et décision tracée |
| GET /api/v1/reseaux | Limitation aux relations autorisées et origine des liens |
| GET /api/v1/audit | Accès habilité, filtre temporel et minimisation des données |

- [ ] Pour chaque route retenue, définir schéma OpenAPI, authentification, autorisations, limites, version, erreurs, identifiant de suivi et politique de rejeu. Tester succès, refus et données invalides.
- [ ] Valider les échanges avec le bac à sable du SI partenaire. Tester lots tardifs, corrections, compte clôturé, connexions simultanées et reprise après interruption.
- [ ] Décider quelles actions mobiles peuvent être différées. Tester ordre de synchronisation, conflits, révocation et absence de double traitement.
- [ ] Mesurer la charge avec les volumes convenus, temps médian et 95e percentile, mémoire et erreurs. Comparer aux objectifs établis en semaine 1 et corriger les goulots.

### Semaine 4 · Recette contradictoire et décision pilote

- [ ] Former les agents, distribuer le guide d’exploitation et faire rejouer les parcours par la caisse sans intervention de l’équipe de développement.
- [ ] Comparer les résultats au processus de référence, par caisse et par profil. Faire examiner les faux négatifs, les biais, les alertes inutiles et le temps de traitement.
- [ ] Faire valider sécurité, conformité, restauration, documentation, coût et assistance par les responsables concernés. Lister les anomalies résiduelles avec propriétaire et échéance.
- [ ] Signer le procès-verbal de recette et décider de l’ouverture limitée, du report ou de l’arrêt. Prévoir un bilan après lancement et une procédure de retour à l’existant.
