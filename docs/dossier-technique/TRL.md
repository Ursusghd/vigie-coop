# Niveau de maturité technologique (TRL)

Pièce du dossier technique S12. Conventions : voir [README.md](README.md).

## 1. Échelle de référence

Les définitions sont celles, standard, de l'échelle TRL (NASA, reprise par
la Commission européenne pour Horizon 2020) :

| TRL | Définition |
|---|---|
| 1 | Principes de base observés |
| 2 | Concept technologique formulé |
| 3 | Preuve expérimentale du concept |
| 4 | Technologie validée en laboratoire (composants intégrés et testés dans un environnement contrôlé) |
| 5 | Technologie validée dans un environnement représentatif (intégration réaliste, données et conditions proches du réel) |
| 6 | Technologie démontrée dans un environnement représentatif (prototype système complet) |
| 7 | Démonstration du prototype système en environnement opérationnel (pilote) |
| 8 | Système complet et qualifié |
| 9 | Système réel prouvé en environnement opérationnel |

## 2. Niveau retenu : **TRL 4**, technologie validée en laboratoire

### Pourquoi le niveau 4 est atteint

| Critère TRL 4 | Preuve | Nature |
|---|---|---|
| Les composants sont réalisés, pas seulement conçus | 13 modules Rust, environ 14 700 lignes (`desktop/src-tauri/src/`), 13 migrations SQL, 49 commandes Tauri (`lib.rs:553-603`) | [Vérifié code] |
| Les composants sont testés isolément | 75 fonctions `#[test]` réparties sur 14 fichiers : identité 18, profilage 13, règles 7, etc. Elles comprennent la génération réelle des PDF et un test de cohérence du catalogue (`catalogue.rs:1105`) | [Vérifié code] (présence des tests). Exécution **non rejouée** pour ce dossier |
| Les composants sont intégrés dans un même système | Une application Tauri unique ouvre les 4 bases et orchestre les modules (`lib.rs:485-551`), avec une API mobile (`api.rs`) et un assistant local (`assistant/`) | [Vérifié code] |
| Démonstration de bout en bout en environnement contrôlé | Parcours alerte, fiche, déclaration, PDF ; exemples dans `demo-exports/` | [Vérifié code] pour la génération des PDF. Mais l'alerte de départ est factice (`desktop/src/data/mock.ts:26`) |
| Algorithmes alignés sur le domaine | Seuils légaux UMOA (`profilage.rs:151-160`), clôture de Tukey (`profilage.rs:140`), liste ONU officielle embarquée (`desktop/src-tauri/assets/liste-onu-consolidee.xml`) | [Vérifié code] |

### Pourquoi le niveau 5 n'est pas atteint

Le TRL 5 suppose une validation dans un environnement **représentatif** :
données réalistes, intégration réelle avec les systèmes d'entrée, conditions
d'exploitation proches du réel. Plusieurs points bloquent :

1. **La chaîne des données réelles est rompue.** Des transactions importées depuis un core banking n'atteignent ni le profilage ni les règles locales : `network.rs:818` écrit dans la base réseau, alors que `profil_transactions` n'est alimentée que par `profilage/demo.rs:78`. Aucune détection comportementale n'a donc pu être validée sur des données d'entrée réalistes.
2. **Une part importante de l'interface reste factice** : 20 fichiers de vues ou de composants lisent `desktop/src/data/mock.ts` ou `clients.ts`, dont le dossier d'alerte, le tableau de bord et tous les écrans front officer (`backlog.md:106-120`).
3. **Pas de sécurité d'exploitation.** L'authentification est désormais vérifiée par le backend (`auth.rs`, S03), mais le mobile garde un contrôle côté client (`mobile/src/auth.ts:50-51`) et il n'existe pas de gestion des comptes (création, désactivation, changement de mot de passe) au-delà du premier compte. L'API est en HTTP clair sur `0.0.0.0` (`api.rs:141`). Les bases ne sont ni chiffrées ni sauvegardées.
4. **Aucune mesure sur le matériel cible.** Les budgets de `config/performance.yaml` (PC à 2 cœurs et 4 Go, 50 000 clients, 3 M de transactions) ne sont ni chargés par le code ni mesurés. Aucun test de charge n'a été fait à cette volumétrie.
5. **Aucune validation par un utilisateur métier ou un juriste n'est documentée** : coexistence de la loi n°2018-17 et de la « Loi 2024-01 » (`README.md` §14), listes PPE fictives.
6. **Pas d'installateur ni de CI** : la reproductibilité suppose de compiler depuis les sources (`README.md` §0).

### Maturité différenciée par sous-système

| Sous-système | TRL estimé | Justification |
|---|---|---|
| Criblage sanctions ONU (`identity.rs`, `watchlist_onu.rs`) | 4, proche de 5 | Liste officielle réelle (instantané XML), 21 tests ; pas de validation sur une base clients réelle |
| Profilage comportemental (`profilage.rs`) | 4 | Algorithme testé (13 tests) uniquement sur les 5 profils de démonstration, aucune entrée réelle branchée |
| PPE (`ppe.rs`) | 3-4 | Mécanique testée ; référentiel PPE fictif (`migrations/007_ppe_seed.sql`) |
| Règles locales (`regles.rs`) | 4 | Testées, versionnées, mais dépendent des mêmes données de démonstration que le profilage |
| Génération des PDF (fiche, déclaration CENTIF) | 4-5 | Fidélité aux gabarits officiels affirmée [Affirmé doc], PDF réels générés en test |
| Graphe réseau + import CSV/Excel (`network.rs`) | 4 | Import fonctionnel avec rapport d'erreurs, mais isolé des moteurs de détection |
| API mobile + PWA | 3-4 | Lecture seule, HTTP clair ; tension HTTPS/hors ligne non résolue (`README.md` §10) |
| Assistant IA local | 4 | Intégration Ollama réelle, boucle locale, repli ; latence à froid d'environ 114 s [Affirmé doc] |
| Interface desktop dans son ensemble | 3-4 | Une partie significative des écrans repose sur des données factices |

Le niveau global d'un système est borné par ses maillons les plus faibles
sur le parcours critique (import, détection, alerte, déclaration). Le TRL
global retenu est donc **4**.

## 3. Ce qui manque pour atteindre le TRL 5

Liste ordonnée par impact sur le parcours critique :

1. **Brancher l'import sur la détection.** Alimenter `profil_clients` et `profil_transactions` depuis l'import core banking (aujourd'hui `network.rs:751-830` → base réseau seulement), puis relancer profilage et règles sur ces données.
2. **Remplacer les données factices** des écrans du parcours critique (`dossier-alerte.ts`, `tableau-bord.ts`, `alertes.ts`) par les données issues des moteurs, et persister l'accusé de lecture art. 19 (aujourd'hui en mémoire, `dossier-alerte.ts:32-37`).
3. **Authentification côté backend** : comptes stockés de façon sûre, session ou jeton émis par Rust, rôle dérivé côté serveur et non plus reçu du frontend, contrôle de rôle sur toutes les commandes de décision.
4. **Jeu de données représentatif et anonymisé** (ou synthétique à la volumétrie cible : 15 000 clients, 800 transactions par jour), passé de bout en bout, avec mesure des budgets de `performance.yaml` sur un PC conforme au matériel cible.
5. **Sécuriser l'API** : écoute sur `127.0.0.1` par défaut, TLS, CORS restreint. **Chiffrer et sauvegarder** les bases.
6. **Faire valider le parcours** par au moins un agent de conformité de Coopec et faire relire les références légales par un juriste. Tracer ces validations par écrit.
7. **Reproductibilité** : installateur NSIS publié, CI qui exécute `cargo test` et `tsc --noEmit`.

## 4. Vers le TRL 6-7 (pour mémoire)

Prototype complet sur le poste d'une Coopec pilote. Données réelles sous
convention, intégration avec le système d'information de la SFD (import
planifié ou API), exploitation pendant une période définie avec mesure
des faux positifs, plan de sauvegarde, résolution du mode mobile (HTTPS ou
application Android native).
