# VIGIE-Coop : plan de test complet avant la revue technique

Pour : l'équipe, sur l'installateur Windows et l'APK construits par la CI.
Toutes les données sont **fictives**, sauf les noms de personnalités
publiques utilisés pour vérifier la détection PPE (c'est leur fonction
publique qui est testée).

Cocher chaque ligne (✅ / ❌) et noter le détail d'un ❌ dans la fiche de
résultats en fin de document. Compter environ 2 h 30 à deux personnes.

---

## 0. Préparation

| # | Action | Résultat attendu |
|---|---|---|
| 0.1 | GitHub → onglet **Actions** → branche `integration/finale` : CI, Installateur Windows, Paquet Linux, APK Android | Les quatre en vert. Sinon, s'arrêter et transmettre le journal de l'étape rouge. |
| 0.2 | Télécharger l'artefact **VIGIE-Coop-installateur-windows** et **l'APK** | Un `.exe` et un `.apk` |
| 0.3 | Supabase (projet de **test**) → SQL Editor : jouer dans l'ordre `schema`, `liaison`, `ppe`, `administration`, `ppe-listes`, `conflits`, `personnes-morales`, `reseaux`, `agences` (ces deux derniers toujours à la fin), puis `donnees-enrichies` et `donnees-demo` | Chaque script se termine sans erreur |
| 0.4 | Jouer `docs/recette/donnees/dossiers_recette.sql` | 8 dossiers `DM-RC-01` à `DM-RC-08` « à compléter » |
| 0.5 | Créer (superadmin) 4 comptes de test : `front.test`, `conformite.test`, `superadmin.test`, `conformite.reseau2` | Comptes visibles dans **Comptes** |
| 0.6 | Préparer les fichiers de `docs/recette/donnees/` sur le poste de test | `comptes_recette.csv`, `transactions_recette.csv`, `transactions_annulation.csv`, `depot_api.json` |

Les jeux de données se régénèrent à l'identique avec
`python scripts/generer-donnees-recette.py`.

## 1. Installation et premier lancement

| # | Action | Résultat attendu |
|---|---|---|
| 1.1 | Installer le `.exe` (SmartScreen : « Exécuter quand même ») | VIGIE-Coop dans le menu Démarrer |
| 1.2 | Lancer | Écran de connexion unique (pas de choix « local / central »), aucun mode démonstration |
| 1.4 | Fermer l'application, ouvrir `%APPDATA%\com.cif.vigiecoop\vigie-coop-profilage.sqlite` avec *DB Browser for SQLite* | **Refusé** : « file is not a database » (la base est chiffrée) |

## 2. Connexion, rôles, sessions

| # | Action | Résultat attendu |
|---|---|---|
| 2.1 | Connexion `conformite.test` : mot de passe puis code à 6 chiffres | Accueil conformité |
| 2.2 | Mauvais code à 6 chiffres | Refus « Code incorrect ou expiré » |
| 2.3 | 5 mauvais mots de passe sur un compte local | Blocage une minute |
| 2.4 | Ne rien toucher 5 minutes | Écran verrouillé, mot de passe demandé |
| 2.5 | Se connecter avec le même compte sur un second poste | Le premier affiche la fenêtre « Vous avez été déconnecté » avec un décompte de 30 s |
| 2.6 | `front.test` : chercher Alertes, Profilage, Journal | Absents du menu ; le front ne voit que les dossiers et les pièces |
| 2.7 | `front.test` : tenter de valider son propre dossier | Impossible (bouton absent ; refusé par la base) |
| 2.8 | `superadmin.test` : ouvrir un client ou une alerte | Impossible ; seulement comptes, journal, rapport, poste |
| 2.9 | Journal (superadmin) : retrouver les connexions, les refus, la fenêtre de session remplacée | Lignes présentes, chaînage vérifié |

## 3. Import core banking et moteurs

Sans mode démonstration, les moteurs du poste démarrent **vides** : tout ce
qui suit vient des fichiers de recette importés.

Compte `conformite.test`, écran **Import données**.

| # | Action | Résultat attendu |
|---|---|---|
| 3.1 | Importer `comptes_recette.csv` (type : comptes) | 15 comptes, 0 rejet |
| 3.2 | Importer `transactions_recette.csv` | 436 lignes, **0 rejet**, une vingtaine d'alertes de profil ; indicateur « Import en cours… » pendant le traitement |
| 3.3 | Réimporter le même fichier | Aucune ligne ajoutée (mises à jour seulement), pas d'alerte en double |
| 3.4 | Importer `docs/exemples/transactions_avec_erreurs.csv` | Rapport ligne par ligne : montant négatif, montant illisible, référence vide, date vide |
| 3.5 | Écran **Profilage** : vérifier chaque client avec le tableau ci-dessous | Conforme au tableau |

Résultats attendus (vérifiés dans le moteur le 13/12/2026) :

| Compte | Client | Ce qui doit se passer |
|---|---|---|
| RC-0001 | KOUDJO Firmin, commerçant | **Aucune alerte** pour son dépôt de 650 000 (habituel pour lui). Une règle fixe à 500 000 l'aurait signalé à tort. |
| RC-0002 | AGBO Rosine, salariée agricole | **Alerte comportementale** : 500 000 contre une médiane d'environ 57 500 |
| RC-0003 | SOSSA Gédéon | **Fractionnement** : 4 dépôts de 4,1 M le même jour, cumul 16,4 M ≥ 15 M |
| RC-0004 | HOUNGBO Aristide | **Seuil espèces** : 21 M ≥ 20 M |
| RC-0005 | DOSSOU Mireille | **Horaire inhabituel** : dépôt au guichet à 2 h 40 |
| RC-0006 | AHOLOU Bertin | **Juridiction à haut risque** : virement de 3,5 M vers l'Iran |
| RC-0007 | ZINSOU Brice, étudiant | Montants très au-dessus du profil (collecte de 5 comptes puis sortie de 1,45 M) |
| RC-0008 à RC-0012 | Les 5 « déposants » | Virements de 300 000 au-dessus de leur profil |

| # | Action | Résultat attendu |
|---|---|---|
| 3.6 | Ouvrir l'alerte de RC-0002 | La phrase donne la période, la **médiane**, le **seuil** (Q3 + 3 × IQR), le **montant observé**, la **confiance** et le verdict d'un seuil fixe |
| 3.7 | Importer `transactions_annulation.csv` (le dépôt de 500 000 d'AGBO est annulé par la caisse) | 1 opération retirée ; l'alerte de RC-0002 passe à **traitée**, motif « opération annulée par la Coopec » |

### 3 bis. Import automatique depuis le core banking

| # | Action | Résultat attendu |
|---|---|---|
| 3b.1 | Écran Import données : relever le **dossier de dépôt** | `…\com.cif.vigiecoop\Depot core banking` |
| 3b.2 | Copier `comptes_recette.csv` dans `comptes\`, puis `transactions_recette.csv` dans `transactions\` | Sous 1 minute : fichiers déplacés dans `traites\`, lignes « réussi » dans l'écran, alertes dans Profilage |
| 3b.3 | Déposer un fichier texte quelconque dans `transactions\` | Déplacé dans `rejetes\` avec un rapport `.txt` ; ligne ❌ à l'écran |
| 3b.4 | (Avec l'informaticien) écrire `connecteur.json` vers une base de test, pilote `sqlite` ou `odbc` (voir `docs/IMPORT_CORE_BANKING.md`, fin) | Extraction toutes les N minutes, visible à l'écran et au journal ; une seconde extraction ne crée aucun doublon |

## 4. Rapprochement d'identités

| # | Action | Résultat attendu |
|---|---|---|
| 4.1 | Écran **Rapprochements** | RC-0013 « ADJOVI Kossi Romaric » et RC-0014 « ADJOVY Kossi » : **même NPI**, même personne inscrite dans deux caisses |
| 4.2 | Ouvrir la paire | Comparaison champ par champ, indice en %, verdicts |
| 4.3 | Confirmer avec un motif, puis Profilage | Solde et cumul consolidés sur les deux comptes |
| 4.4 | RC-0015 « ADJOVI Kossi » (autre NPI, autre naissance) | **Pas** fusionné automatiquement ; s'il est proposé, l'écarter avec un motif |
| 4.5 | Annuler le rapprochement confirmé en 4.3 (motif obligatoire) | Le lien repasse en examen, la consolidation est défaite, l'action est au journal |

## 5. Sanctions et PPE

### 5.1 Liste ONU

| # | Action | Résultat attendu |
|---|---|---|
| 5.1.1 | Écran **Listes** | Source « Conseil de sécurité de l'ONU », date de la liste, dernière tentative ; avertissement si plus de 7 jours |
| 5.1.2 | Recherche : prendre un nom réel de la liste affichée, le saisir avec **une lettre changée** | La correspondance ressort, avec son indice |
| 5.1.3 | Recherche : un nom ordinaire (« SEGLA Ornella ») | Aucune correspondance |

### 5.2 Circuit PPE dans la base centrale

| # | Action | Résultat attendu |
|---|---|---|
| 5.2.1 | `front.test` : compléter `DM-RC-01` à `DM-RC-08` (pièce, adresse, profession, question PPE « non ») et transmettre | Dossiers « transmis » |
| 5.2.2 | `conformite.test` : valider les 8 dossiers | 8 clients créés |
| 5.2.3 | Écran **PPE**, « À examiner » | Cas attendus ci-dessous ; **aucun** cas pour DM-RC-07 et DM-RC-08 |
| 5.2.4 | Ouvrir un cas, « Autoriser la relation » sans origine du patrimoine | Refusé : origine du patrimoine et des fonds obligatoires |
| 5.2.5 | Autoriser avec origines et mot de passe | Statut « autorisée », réévaluation à 3 ans |

| Dossier | Saisi | Attendu |
|---|---|---|
| DM-RC-01 | GNASSINGBE Faure Essozimna | PPE Togo trouvée (nom exact) |
| DM-RC-02 | GNASSIGBE Faure | PPE trouvée malgré la lettre manquante |
| DM-RC-03 | TALLON Patrise | PPE Bénin trouvée malgré deux fautes |
| DM-RC-04 | WADAGNY Romuald | PPE Bénin trouvée (y au lieu de i) |
| DM-RC-05 | TALON Claudine | Membre de la famille d'une PPE (base Wikidata) |
| DM-RC-06 | SALL Macky | Ancienne PPE (Sénégal) |
| DM-RC-07, 08 | HOUNKANRIN Bienvenu, SEGLA Ornella | Aucun cas |

Les correspondances aux listes officielles dépendent du dernier passage du
robot PPE (chaque matin) : vérifier d'abord, dans l'écran PPE, que les pays
concernés ont des « personnes connues ».

### 5.3 Recherche tolérante dans les listes officielles

Écran **PPE**, barre de recherche en haut.

| Tapé | Premier résultat attendu | Mention |
|---|---|---|
| `faure gnassingbe` | Faure Essozimna Gnassingbé | aucune (exact) |
| `faure gnassigbe` | Faure Essozimna Gnassingbé | « nom approchant » |
| `faur gnasingbe` | Faure Essozimna Gnassingbé | « nom approchant » |
| `gnass` | les Gnassingbé | début de mot |
| `talont patrise` | Patrice Talon | « nom approchant » |
| `wadagny` | Romuald Wadagni | « nom approchant » |
| `dogbe tomega` | Victoire Tomégah Dogbé | « nom approchant » |
| `ministre` | Personnes dont la fonction contient « ministre » | recherche par fonction |
| `xyzabc` | « Aucune personne trouvée, même en tolérant des fautes » | — |

## 6. Personne morale

| # | Action | Résultat attendu |
|---|---|---|
| 6.1 | `front.test` : ouvrir `DM-PM-001` (GIE Les Transformatrices de Gbégamey) | Champs de l'entité : raison sociale, forme, RCCM, siège, représentant, statuts vus |
| 6.2 | Transmettre sans bénéficiaire effectif | « Reste à fournir » le demande |
| 6.3 | Ajouter deux bénéficiaires (40 % et 70 %) | Refus : parts supérieures à 100 % |
| 6.4 | Corriger (40 % + 35 %), compléter, transmettre ; valider en conformité | Client créé avec ses bénéficiaires effectifs (fiche client) |

## 7. Alertes, analyse, déclaration

| # | Action | Résultat attendu |
|---|---|---|
| 7.1 | `conformite.test` → Alertes → ouvrir une alerte | Mot de passe demandé ; motifs, fondement légal, graphe si réseau |
| 7.2 | « Prendre en charge » puis « Geler les avoirs » (motif, mot de passe) | Dispositions enregistrées, visibles sur le téléphone |
| 7.3 | Même disposition une seconde fois | Refusée (déjà prise) |
| 7.4 | Fiche d'analyse → avis « Déclaration à la CENTIF » → Déclaration de soupçon → PDF | PDF dans `%APPDATA%\com.cif.vigiecoop\Exports\Déclarations CENTIF\` ; chaque page porte « CONFIDENTIEL - art. 25 », l'auteur et la date |
| 7.5 | Journal du poste | Export PDF tracé avec l'auteur |
| 7.6 | Aide à l'analyse depuis l'alerte | Conseils prédéfinis, consultation tracée au journal |

## 8. API du poste

PowerShell, sur le poste (l'application ouverte) :

```powershell
$app = "$env:APPDATA\com.cif.vigiecoop"
$si  = Get-Content "$app\api-integration-token.txt"
$tel = Get-Content "$app\api-token.txt"
curl.exe http://127.0.0.1:4737/api/v1/sante
curl.exe -H "x-vigie-token: $tel" "http://127.0.0.1:4737/api/v1/sanctions?page=1&taille=5"
curl.exe -H "x-vigie-token: $si" "http://127.0.0.1:4737/api/v1/alertes?statut=ouverte&source=toutes"
curl.exe -H "x-vigie-token: $si" http://127.0.0.1:4737/api/v1/clients/imp-RC-0002/risque
curl.exe -X POST -H "x-vigie-token: $si" -H "Content-Type: application/json" -d '{\"nom\":\"GNASSIGBE\",\"prenoms\":\"Faure\"}' http://127.0.0.1:4737/api/v1/screening
curl.exe -X POST -H "x-vigie-token: $tel" -H "Content-Type: application/json" -d '{\"nom\":\"TEST\",\"prenoms\":\"Fictif\"}' http://127.0.0.1:4737/api/v1/screening
curl.exe -X POST -H "x-vigie-token: $si" -H "Content-Type: application/json" --data-binary "@docs\recette\donnees\depot_api.json" http://127.0.0.1:4737/api/v1/transactions
curl.exe -H "x-vigie-token: faux" http://127.0.0.1:4737/api/v1/alertes
```

| # | Attendu |
|---|---|
| 8.1 | `sante` : `{"statut":"ok", … "api":"v1"}` |
| 8.2 | `sanctions` : page `{donnees, page, taille, total}` |
| 8.3 | `alertes` : alertes du poste (`source: profilage / regle_locale`) et de la file commune (`base_centrale`, avec `copieDu`) |
| 8.4 | `risque` de RC-0002 : niveau `moyen`, motif chiffré |
| 8.5 | `screening` (jeton SI) : `conclusion` et correspondances |
| 8.6 | `screening` avec le jeton du téléphone : **403** `portee_insuffisante` |
| 8.7 | Dépôt `depot_api.json` : 1 client créé, 25 opérations, alerte pour le dépôt de 2,5 M, `alertesEnFileVersBaseCentrale` ≥ 1 |
| 8.8 | Jeton faux : **401** `jeton_invalide`, refus inscrit au journal |
| 8.9 | Navigateur : `http://127.0.0.1:4737/api/docs` | Page Swagger avec les 8 routes |
| 8.10 | Relancer le poste avec `$env:VIGIE_API_RESEAU="1"` ; écran Import données | « HTTPS (ouverte au réseau) » et empreinte SHA-256 ; `https://<IP>:4737/api/v1/sante` répond (certificat à accepter), `http://<IP>:4737` ne répond plus |
| 8.11 | Postman : importer `docs/postman/VIGIE-Coop-API.postman_collection.json` | Les 7 requêtes passent (la dernière doit rendre 403) |

## 9. Sans réseau : poste

| # | Action | Résultat attendu |
|---|---|---|
| 9.1 | En ligne : `conformite.test`, ouvrir Alertes, Validation, Clients, une fiche client, PPE | Données à jour |
| 9.2 | **Couper le Wi-Fi** (et le câble) | Aucun message « injoignable » ; au plus « données du JJ/MM à HHhMM » |
| 9.3 | Ouvrir une alerte, « Geler les avoirs » (motif, mot de passe) | Accepté ; l'action apparaît « en attente d'envoi » ; barre d'état « 1 action en attente d'envoi » |
| 9.4 | Valider un dossier transmis | Accepté, en attente |
| 9.5 | Importer `transactions_recette.csv` | Fonctionne normalement |
| 9.6 | Profilage, Règles, Listes, Rapprochements, Performance, PDF | Fonctionnent |
| 9.7 | PPE : cases de surveillance des pays, OpenSanctions ; Comptes (superadmin) | Grisés « nécessite Internet » |
| 9.8 | Se déconnecter, se reconnecter **sans réseau** | Connexion acceptée sans code (dernière connexion avec code < 7 jours) |
| 9.9 | Identifiant inconnu sur ce poste, sans réseau | Refus clair « première connexion sur ce poste… » |
| 9.10 | **Rétablir le Wi-Fi**, attendre 30 s | Les actions partent ; compteur à 0 ; le téléphone voit le gel |
| 9.11 | Journal du poste | `acte_en_attente`, puis `acte_envoye` (ou `acte_refuse` avec la raison) |
| 9.12 | Pendant la coupure, faire modifier le même dossier par un autre agent en ligne, puis rétablir | L'acte du poste est **refusé** (conflit de version) et signalé |

## 10. Sans réseau : téléphone (APK)

| # | Action | Résultat attendu |
|---|---|---|
| 10.1 | Installer l'APK, se connecter en ligne (`conformite.test`), ouvrir les alertes et une fiche | Données à jour |
| 10.2 | **Mode avion** | Les listes restent affichées avec « Base centrale · copie du JJ/MM à HHhMM » |
| 10.3 | Prendre une disposition | Gardée sur le téléphone, marquée « en attente d'envoi » |
| 10.4 | `front.test` : compléter et transmettre un dossier en mode avion | « Pas de réseau : la saisie est gardée sur ce téléphone… » |
| 10.5 | Fermer complètement l'application, la rouvrir en mode avion, se connecter | Connexion acceptée sans code ; copies présentes |
| 10.6 | Quitter le mode avion | « Réseau revenu : N enregistrements faits hors ligne sont partis » |
| 10.7 | 5 minutes sans toucher | Session fermée, retour à la connexion |

## 11. Téléphone dans un navigateur (chiffrement)

| # | Action | Résultat attendu |
|---|---|---|
| 11.1 | Ouvrir l'application mobile en **HTTPS** (ou `localhost`), se connecter | Fonctionne |
| 11.2 | Outils de développement → Application → Local Storage et Session Storage | Valeurs `vigiecoop.mobile.*` qui commencent par `vc1:` (chiffrées) ; aucun nom ni jeton lisible |
| 11.3 | Recharger la page | Toujours connecté, jeton du poste toujours présent dans les réglages |

## 12. Plusieurs réseaux

| # | Action | Résultat attendu |
|---|---|---|
| 12.1 | SQL : `update public.vigie_profils set reseau = 'Réseau B', coopec = 'Coopec B' where identifiant = 'conformite.reseau2';` | 1 ligne |
| 12.2 | Se connecter en `conformite.reseau2` (poste ou téléphone) | **Aucune** alerte, aucun dossier, aucun client du réseau de démonstration |
| 12.3 | Avec `conformite.test` | Tout reste visible |

## 12 bis. Agences

| # | Action | Résultat attendu |
|---|---|---|
| 12b.1 | Superadmin → Comptes → Nouveau compte | Le champ Agence est une **liste** (agences de la table `branches`) ; sans agence choisie, création refusée |
| 12b.2 | Créer `front.bohicon` et `conformite.bohicon` (agence Bohicon), garder `front.test` / `conformite.test` (agence Dantokpa) | Comptes créés avec leur agence |
| 12b.3 | `front.bohicon` : liste des dossiers | Seulement les dossiers de l'agence Bohicon |
| 12b.4 | `conformite.bohicon` : Validation | Seulement les dossiers transmis de Bohicon ; ceux de Dantokpa n'apparaissent pas |
| 12b.5 | `conformite.bohicon` : Alertes, Profilage, PPE | Toutes les alertes du réseau restent visibles |
| 12b.6 | Superadmin → bouton **Agence** sur `conformite.bohicon` → Dantokpa | Il voit désormais les dossiers de Dantokpa et plus ceux de Bohicon ; changement inscrit au journal |

## 13. Superadmin et poste

| # | Action | Résultat attendu |
|---|---|---|
| 13.1 | Créer, suspendre, réactiver un compte | Effet immédiat ; un compte suspendu est refusé à sa prochaine action |
| 13.2 | Rapport d'activité, export PDF | PDF dans `Exports\Rapports d'activité` |

## 14. Tests automatisés (avant chaque envoi)

```powershell
cd desktop\src-tauri; cargo test --locked
cd ..\; npx tsc --noEmit; node --test tests\*.test.cjs
cd ..\mobile; npx tsc --noEmit; node --test tests\*.test.cjs
cd ..\robot-ppe; python -m unittest tests_extraction; python ..\scripts\test-profilage-sql.py
```

Attendu au 13/12/2026 : 159 tests Rust, 6 tests poste, 11 tests
téléphone, 31 + 2 tests robot, tous réussis.

---

## Fiche de résultats

| Section | Testeur | ✅ | ❌ | Détail des ❌ (écran, message, capture) |
|---|---|---|---|---|
| 0 Préparation | | | | |
| 1 Installation | | | | |
| 2 Connexion, rôles | | | | |
| 3 Import, moteurs | | | | |
| 4 Rapprochements | | | | |
| 5 Sanctions, PPE | | | | |
| 6 Personne morale | | | | |
| 7 Alertes, déclaration | | | | |
| 8 API | | | | |
| 9 Sans réseau poste | | | | |
| 10 Sans réseau téléphone | | | | |
| 11 Chiffrement navigateur | | | | |
| 12 Plusieurs réseaux | | | | |
| 13 Superadmin | | | | |
| 14 Tests automatisés | | | | |
