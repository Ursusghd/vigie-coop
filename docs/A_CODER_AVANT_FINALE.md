# VIGIE-Coop : ce qui reste à coder avant la finale

État au 13 décembre 2026 au soir. Liste tirée de la grille A du jury
(revue technique du lundi 14), **vérifiée dans le code** : seul ce qui
manque ou est incomplet figure ici. Les tests ne sont pas dans ce fichier.

Légende : 🔴 indispensable pour demain · 🟠 fortement recommandé · 🟢 si le temps le permet.

---

## Déjà en place : ne pas refaire

Pour ne pas perdre de temps, voici ce que le code fait déjà. C'est vérifié.

- **Droits côté serveur** : rôles contrôlés dans `auth.rs` et par les règles d'accès de la base centrale. Un front officer ne peut pas valider son propre dossier.
- **Double authentification** obligatoire sur la base centrale. Un compte suspendu est refusé à chaque appel. Une seule session par compte et par type d'appareil.
- **Expiration de session sur le poste** : verrouillage après 5 min d'inactivité, fin de session côté Rust après 30 min.
- **Journal d'audit** : en ajout seul, chaîné par SHA-256. Il garde l'auteur, le réseau, la Coopec, l'agence, l'action, la cible et le détail. Les tentatives non authentifiées y sont aussi.
- **Double prise en charge** d'une alerte ou d'un dossier : bloquée par `for update` dans la base centrale.
- **Réimport** : les doublons sont fusionnés (`ON CONFLICT … DO UPDATE`), avec un rapport d'erreurs ligne par ligne et l'avertissement « ligne répétée ».
- **Opérations annulées** : écartées du profilage. La consolidation redevient séparée si une fusion d'identités est annulée.
- **Rapprochement d'identités** : indice en %, comparaison champ par champ avec un verdict, décision humaine nominative.
- **Profil comportemental** : niveau de confiance calculé, minimum de 10 opérations pour un profil fiable.
- **Assistant IA** : facultatif, il gère l'absence d'Ollama et ne prend aucune décision.
- **Poste** : barre d'état « Base centrale en ligne / injoignable », envoi automatique au retour du réseau.
- **Téléphone** : file d'attente hors ligne, renvoi automatique quand le réseau revient.
- **Paquets** : installateur Windows, APK et paquet `.deb` construits par GitHub Actions.

---

> **13 décembre 2026, soir** : tout ce qui précède « Installation » est codé.
> Vérifié : compilation Rust (avec et sans chiffrement pour le code de la
> clé), TypeScript et Vite des deux applications, syntaxe SQL et PL/pgSQL des
> nouveaux scripts par l'analyseur de PostgreSQL. **Non vérifié ici** :
> la construction SQLCipher (OpenSSL demande un Perl Windows absent de ce
> poste, la CI GitHub l'a), le plugin Android du coffre (pas de SDK Android
> ici), et le passage des scripts `personnes-morales.sql` et `reseaux.sql`
> sur la base Supabase.

## A1 · Robustesse fonctionnelle (20 %)

- [x] 🔴 **Écrans du poste autonome (sans compte central) encore branchés sur des données fictives** (`desktop/src/data/mock.ts`, `data/clients.ts`) :
  - côté conformité : `conformite/tableau-bord.ts`, `views/alertes.ts`, `dossier-alerte.ts`, `fiche-client.ts`, `repertoire.ts`, `rapports.ts`, `validation-liste.ts`, `validation-detail.ts` ;
  - côté front officer : `front/tableau-bord.ts`, `liste-membres.ts`, `fiche-membre.ts`, `historique.ts`.

  Avec un compte central, ces routes sont remplacées par les écrans `views/central/*`, qui lisent les vraies données. Il faut donc choisir l'une de ces deux voies :
  - (a) **masquer ces écrans en mode autonome**, et faire la démo uniquement avec un compte central. C'est rapide et sans risque ;
  - (b) les brancher sur les moteurs Rust.

  Recommandation : (a) ce soir.
- [x] 🔴 **Téléphone, mode démonstration** : `mobile/src/data.ts` fournit des alertes fictives (`seConnecterDemo`). Il faut s'assurer que ce mode n'est jamais proposé avec un compte central.
- [x] 🟠 **Opération annulée après coup** : quand un réimport passe une opération déjà profilée au statut « annulée », il faut la retirer du profil et recalculer la baseline du client. Aujourd'hui, seules les opérations annulées dès l'import sont écartées.
- [x] 🟠 **Doubles soumissions** : désactiver le bouton pendant l'envoi sur tous les formulaires qui écrivent. Seuls 17 endroits le font aujourd'hui. Priorité : la disposition d'une alerte, la décision sur un dossier, la décision sur un rapprochement, l'import.
- [x] 🟠 **Messages d'erreur** : une fonction commune qui transforme une erreur technique (Rust, Supabase, réseau) en phrase claire pour l'agent, sur le poste et sur le téléphone.
- [x] 🟠 **Personnes morales et bénéficiaires effectifs** : compléter la saisie champ par champ dans le dossier d'ouverture. Aujourd'hui, c'est un seul champ.

## A2 · Sécurité (15 %)

- [x] 🔴 **Comptes de démonstration actifs par défaut.** `VIGIE_DONNEES_DEMO` absente vaut « oui » (`demo_mode.rs`). Les comptes de démo, avec le mot de passe `demo`, existent donc sur une installation réelle (`auth.rs`, `COMPTES_DEMO`). Il faut :
  - inverser le défaut pour l'installateur, ou désactiver ces comptes dès qu'un compte central est configuré ;
  - prévoir alors un **premier compte administrateur** (voir A3).
- [x] 🔴 **Bases SQLite locales non chiffrées**, alors que la fiche du jury annonce « données stockées chiffrées ». Rien n'est en place : pas de SQLCipher dans `Cargo.toml`. Il faut :
  - passer `rusqlite` à la variante SQLCipher (`bundled-sqlcipher-vendored-openssl`) ;
  - générer la clé au premier lancement et la ranger dans le coffre du système (Windows Credential Manager, ou DPAPI, via la crate `keyring`) ;
  - poser `PRAGMA key` à l'ouverture des 4 bases ;
  - migrer les bases existantes avec `sqlcipher_export`, ou les recréer à partir des données de démo.

  Ce changement touche la compilation : à faire en premier ou pas du tout. Sinon, préparer une réponse écrite claire.
- [x] 🔴 **API du poste (port 4737) en HTTP** quand `VIGIE_API_RESEAU=1`. Il faut :
  - la servir en TLS : `axum-server` + `rustls`, certificat auto-signé généré au premier lancement ;
  - afficher l'empreinte du certificat au moment de l'appairage avec le téléphone.

  Autre voie : ne garder l'API qu'en local et faire passer le téléphone uniquement par la base centrale, qui est déjà en HTTPS.
- [x] 🔴 **Téléphone : pas de verrouillage par inactivité.** Il n'y a que l'expiration du jeton. Il faut le même comportement que le poste : verrouillage après 5 min sans activité, fin de session après 30 min.
- [x] 🟠 **Jetons du téléphone en clair dans `localStorage`** (`network-api.ts`, `central.ts`). Dans l'APK, il faut les ranger dans le stockage sécurisé du système (plugin Capacitor de stockage sécurisé, Keystore Android).
- [x] 🟠 **PDF exportés en clair** (rapport, fiche d'analyse, déclaration CENTIF). Il faut :
  - les enregistrer dans le dossier de l'application plutôt que dans Documents ;
  - tracer chaque export dans le journal (qui, quoi, quand) ;
  - ajouter un filigrane « CONFIDENTIEL – art. 25 » avec le nom de l'agent.
- [x] 🟢 Sauvegarde chiffrée et restauration des bases locales.
- [x] 🟢 Rotation des clés de chiffrement.

## A3 · Intégration et déployabilité (20 %)

### API

L'API n'a que deux routes : `/api/sante` et `/api/sanctions`.

- [x] 🔴 **Swagger UI** : servir `docs/openapi.yaml` et une page Swagger UI sur `GET /api/docs`, depuis l'API Axum.
- [x] 🔴 **Versionner** : exposer les routes sous `/api/v1/…`, en gardant les anciennes en alias.
- [x] 🔴 **Réponses d'erreur uniformes** : `{ "erreur": { "code": "...", "message": "..." } }`, avec les bons codes HTTP (400, 401, 403, 404, 422, 500).
- [x] 🟠 Nouvelles routes, seulement si le reste est fait, dans cet ordre :
  1. `POST /api/v1/screening` : filtrer un nom (sanctions et PPE) avec le moteur `identity.rs` existant ;
  2. `GET /api/v1/alertes` : la file des alertes calculées ;
  3. `GET /api/v1/clients/{id}/risque` : profil, confiance, alertes du client ;
  4. `POST /api/v1/transactions` : recevoir des opérations, en réutilisant le chemin de l'import.

  Chaque route doit avoir une validation des entrées, un contrôle du rôle par opération et une description dans l'OpenAPI.
- [x] 🟢 Pagination, limite du nombre de requêtes, collection Postman.

### Plusieurs réseaux

- [x] 🔴 **Aucune séparation des données entre réseaux.** Le réseau, la Coopec et l'agence sont sur le profil et dans le journal, mais les règles d'accès (`central/schema.sql` : `vigie_alertes_conformite`, `vigie_dossiers_lecture`) laissent un agent voir les alertes et les dossiers de **tous** les réseaux. Il faut :
  - ajouter `reseau` (et `coopec`) sur `vigie_alertes`, `vigie_dossiers` et la liaison avec `companies` ;
  - ajouter `p.reseau = (profil de l'agent).reseau` dans chaque règle de lecture et chaque fonction d'écriture ;
  - pour le superadmin, laisser la lecture de tous les réseaux pour le rapport d'activité, sans accès au contenu des alertes.
- [x] 🔴 **Identifiants des clients et des comptes** : préfixer, ou contraindre l'unicité sur (réseau, numéro), pour qu'un même numéro de compte dans deux réseaux ne se mélange pas à l'import.
- [~] 🟠 Seuils et règles locales réglables par réseau. Les règles locales existent par Coopec, mais pas par réseau. *Fait côté base (`vigie_reglages_reseau`, fonctions `vigie_reglages_mon_reseau` / `vigie_regler_mon_reseau`) ; pas encore d'écran, et le moteur du poste ne lit pas encore ces seuils.*

### Installation

- [ ] 🔴 **Premier compte administrateur** : sans données de démo, le poste autonome n'a aucun compte. Il faut un écran de premier lancement qui crée le compte administrateur, avec un mot de passe d'au moins 12 caractères.
- [ ] 🟠 **Écran « À propos / état »** :
  - version de l'application et de la base ;
  - état de la base centrale, d'Ollama et de l'API ;
  - date de la liste ONU et des listes PPE.

## A4 · Conformité métier et explicabilité (20 %)

### Profilage et fausses alertes : ce que le jury viendra regarder chez nous (guide, p. 7)

- [ ] 🔴 **Écran « Performance du moteur »** (c'est une fonction de l'application, pas un test) :
  - sur les cas étiquetés des données enrichies (`central/donnees-enrichies.sql`, « cas à détecter »), afficher vrais et faux positifs, vrais et faux négatifs, précision, rappel et F1 ;
  - **mettre côte à côte le moteur comportemental et une règle à seuil fixe** (par exemple tout dépôt ≥ 500 000 FCFA) ;
  - permettre d'exporter le résultat en CSV ou en PDF.

  `central/evaluation-ppe.sql` fait déjà cette mesure pour les noms PPE : reprendre la même forme.
- [ ] 🔴 **Dans chaque alerte de profilage**, afficher les valeurs réellement calculées :
  - montant habituel (médiane), seuil du client (Q3 + 3 × IQR), montant observé ;
  - niveau de confiance du profil ;
  - **« une règle à seuil fixe de X FCFA aurait / n'aurait pas alerté »**.

  Les valeurs existent dans `profil_clients` (`profilage.rs`), mais l'écran d'alerte central ne les montre pas.
- [ ] 🔴 **Écart interquartile nul** (dépôts toujours identiques) : le seuil devient alors égal au montant habituel, et le moindre écart déclenche une alerte. Il faut un plancher (par exemple un pourcentage de la médiane) et une confiance « faible ». Rien n'est en place dans `profilage.rs`.
- [ ] 🔴 **Comptes dormants réactivés** : la règle n'existe que dans le catalogue, aucune détection n'est codée. Il faut l'ajouter à `reseaux.rs` ou `regles.rs` : compte sans mouvement depuis N mois, puis des flux importants. MULE-HUNT l'annonce : le jury comparera.
- [ ] 🟠 Saisonnalité : profil par période de l'année pour les activités saisonnières.

### Identité, sanctions, PPE

- [ ] 🟠 **Annuler un rapprochement confirmé par erreur** : le backend sait défaire la consolidation (`profilage.rs`), mais il n'y a ni bouton ni commande. Il faut un bouton avec un motif obligatoire et une trace dans le journal.
- [ ] 🟠 **Liste ONU** :
  - mise à jour planifiée (aujourd'hui elle n'est que manuelle) ;
  - date et source affichées en permanence ;
  - **indicateur de péremption** (liste plus vieille que N jours).
- [ ] 🟠 **PPE** : propagation au conjoint déclaré (rang 2), qui n'est pas couverte (backlog).

### Assistant IA

- [ ] 🔴 **Tracer chaque consultation de l'assistant** dans le journal d'audit : qui, quelle alerte ou quel client, quand. Rien n'est écrit dans le journal aujourd'hui.
- [ ] 🟠 **Masquer avant envoi au modèle** ce qui n'est pas utile à l'analyse : numéro d'identité, téléphone, adresse, numéros de compte complets.

## A5 · Conditions des SFD (10 %)

- [ ] 🔴 **Téléphone** : un bandeau visible « En ligne / Hors ligne », avec le nombre d'actions en attente et l'heure de la dernière synchronisation réussie. La file existe, mais elle n'est pas visible en permanence.
- [ ] 🟠 Indicateur de chargement sur tous les appels longs : import, analyse, PDF, assistant.
- [ ] 🟠 Import volumineux sans figer l'écran : lancer le travail en tâche de fond côté Rust et suivre la progression.
- [ ] 🟢 Gestion des conflits quand deux agents modifient la même chose hors ligne.

---

## Ordre conseillé pour ce soir

| # | Lot | Critère | Durée estimée |
|---|---|---|---|
| 1 | Masquer les écrans fictifs en mode autonome ; comptes de démo désactivés hors démo et premier administrateur | A1, A2 | 1 h 30 |
| 2 | Alerte de profilage avec ses valeurs et la comparaison au seuil fixe ; écart interquartile nul | A4 | 1 h 30 |
| 3 | Écran « Performance du moteur » (précision, rappel, F1, comparaison au seuil fixe) | A4 | 2 h |
| 4 | Séparation des réseaux dans les règles d'accès de la base centrale | A3 | 1 h 30 |
| 5 | Swagger UI, `/api/v1`, erreurs uniformes | A3 | 1 h |
| 6 | Journal des consultations de l'assistant ; verrouillage du téléphone par inactivité ; bandeau en ligne / hors ligne | A2, A4, A5 | 1 h 30 |
| 7 | Comptes dormants réactivés | A4 | 1 h |
| 8 | Chiffrement SQLCipher et TLS de l'API, seulement s'il reste du temps et une machine pour recompiler | A2 | 2 h et plus |

Tout ce qui reste en 🟠 et 🟢 sert de **feuille de route** au pitch du mardi (critère B5).
