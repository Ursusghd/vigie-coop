# Tests automatisés — VIGIE-Coop

Ce document répond à l'exigence CIF **S09 Tests** : « tests automatisés
exécutables sur le dépôt tel que livré, résultat reproduit en revue ».

> **Statut de la CI : jamais exécutée à ce jour.** Le workflow
> `.github/workflows/ci.yml` vient d'être ajouté et n'a encore tourné ni sur
> GitHub ni ailleurs. Aucun résultat n'est donc revendiqué ici : le résultat
> (vert ou rouge) est à **reproduire en revue**, soit en local avec les
> commandes ci-dessous, soit en consultant le premier run GitHub Actions.

## 1. Lancer les tests en local

### Prérequis communs

- Rust stable (via [rustup](https://rustup.rs)) ;
- Node.js 22 (Vite 8 du desktop exige au minimum Node 20.19 / 22.12) et npm ;
- aucune base de données externe : les tests utilisent SQLite embarqué
  (`rusqlite` en mode `bundled`), en mémoire ;
- aucun accès réseau requis pour les tests unitaires.

### Linux (Debian/Ubuntu)

Dépendances système Tauri 2 (liste officielle,
<https://v2.tauri.app/start/prerequisites/#linux>) :

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libgtk-3-dev pkg-config
```

Puis :

```bash
# Backend Rust
cd desktop/src-tauri
cargo test --locked

# Frontend desktop (vérification de types uniquement)
cd ../          # desktop/
npm ci
npx tsc --noEmit

# PWA mobile (vérification de types uniquement)
cd ../mobile
npm ci
npx tsc --noEmit
```

### Windows

Prérequis : Microsoft C++ Build Tools (charge « Développement Desktop en
C++ ») et WebView2 (présent par défaut sous Windows 10/11), Rust stable
(toolchain MSVC), Node.js 22.

```powershell
cd desktop\src-tauri
cargo test --locked

cd ..
npm ci
npx tsc --noEmit

cd ..\mobile
npm ci
npx tsc --noEmit
```

Attention, sous Windows, aux deux tests `genere_un_exemplaire_de_demonstration`
(voir §4) qui écrivent dans un chemin absolu propre au poste du développeur.

Pour lancer un seul module : `cargo test identity::` ; pour un seul test :
`cargo test nom_du_test`.

## 2. Inventaire des tests Rust

Tous les tests sont des tests unitaires (`#[test]`) placés dans des modules
`#[cfg(test)]` à l'intérieur des fichiers sources de `desktop/src-tauri/src/`.
Il n'y a ni dossier `tests/` d'intégration, ni test `#[ignore]`, ni test
asynchrone.

**Total : 75 tests** (comptés par `grep "#\[test\]"` sur le dépôt livré).

| Module | Tests | Ce qui est couvert |
|---|---:|---|
| `identity.rs` | 18 | Algorithmes de similarité (Jaro-Winkler, Levenshtein), rapprochement de noms (ordre, variantes phonétiques, initiales, rejet du patronyme commun seul), criblage sanctions (cas de la maquette, saisie manuelle, homonymes non ressemblants), recherche de doublons avant création, décisions de rapprochement (gel après décision, report modifiable), groupes de fusion (seules les confirmées, fusions en chaîne), signaux vers les modules aval, import de la liste ONU embarquée et criblage sur la liste réelle |
| `profilage.rs` | 13 | Migration idempotente (ajout de colonne, rattrapage de l'étape 011), catégorisation à l'inscription, alertes de dépassement de montant, juridiction à risque (insensible aux accents/casse), alerte horaire, baseline insuffisante, candidat à réévaluation, fractionnement entre dossiers d'une même personne, virements internes exclus du cumul, consolidation réversible, réévaluation gelée après décision |
| `regles.rs` | 7 | Règles locales : rejet d'une règle mal formée, phrase générée (pas de blocage automatique), création/liste, versionnage et historique, déclenchement sur montant isolé, cumul journalier, fenêtre glissante (un seul déclenchement par franchissement) |
| `network.rs` | 5 | Graphe relationnel : familles de relations d'une personne physique, représentants d'une personne morale, motifs transactionnels avec preuves, profondeur de parcours, couverture de tous les codes de relation |
| `ppe.rs` | 5 | Détection PPE (ministre et DG qualifié reconnus, DG d'entreprise privée rejeté), propagation familiale (père, enfant, fratrie), approbation exigeant l'origine du patrimoine, signal aval toujours « surveillance », jamais bloquant |
| `catalogue.rs` | 5 | Cohérence du catalogue de détection : codes uniques, fondement légal réservé aux obligations, scénarios ne référençant que des règles existantes, justification des règles écartées, présence du scénario « réseau sanctionné » |
| `fiche_analyse.rs` | 4 | PDF de fiche d'analyse réellement écrit (en-tête `%PDF-`), retour à la ligne sans perte de mots, refus d'export pour un acteur hors conformité, génération d'un exemplaire de démonstration |
| `watchlist_onu.rs` | 3 | Parseur XML de la liste ONU (sur un extrait en dur) : personnes et entités, intervalle de naissance et motif absent, rejet d'un fichier non-ONU |
| `declaration_soupcon.rs` | 3 | PDF de déclaration de soupçon réellement écrit, présence des 18 indices du formulaire papier, génération d'un exemplaire de démonstration |
| `schema_version.rs` | 2 | Garde-fou de version de schéma : version 0 sur base neuve, relecture de la version écrite |
| `reports.rs` | 1 | PDF de rapport réellement écrit (en-tête `%PDF-`) |
| **Total** | **75** | |

### Écart avec le README

La section 15 du `README.md` annonce **66 tests**. Le dépôt livré en
contient **75** : le README n'a pas été mis à jour après l'ajout de tests
(probablement les 9 tests les plus récents). C'est le chiffre de 75 qui fait
foi ; le README est à corriger.

### Tests qui touchent le disque ou dépendent de l'OS

- `reports.rs`, `fiche_analyse.rs`, `declaration_soupcon.rs` —
  `produit_un_fichier_pdf_valide` : écrivent un PDF dans le répertoire
  temporaire du système (`std::env::temp_dir()`, nom unique par UUID) puis le
  suppriment. Portables.
- `fiche_analyse.rs` et `declaration_soupcon.rs` —
  `genere_un_exemplaire_de_demonstration` : **ce ne sont pas des tests de
  correction** mais des générateurs de PDF de démonstration. Ils écrivent dans
  un chemin Windows codé en dur
  (`C:\Users\VICTUS\OneDrive\Bureau\CIF\demo-exports`) et ne suppriment pas le
  fichier. Voir §4.
- Tous les tests de base de données utilisent SQLite en mémoire : pas de
  fichier créé.
- Les polices PDF sont les polices intégrées (Helvetica) et les images sont
  embarquées à la compilation (`include_bytes!`) : aucune dépendance aux
  polices du système.

### Réseau

Les tests du parseur ONU utilisent des données embarquées.

## 3. Couverture complémentaire et limites

Après installation des dépendances npm des deux applications, lancer depuis la racine :

```bash
node --test desktop/tests/*.test.cjs mobile/tests/*.test.cjs
python3 scripts/test-profilage-sql.py -v
```

Les tests couvrent le tableau de bord, le rapport, la reprise des dossiers mobiles et les soldes par devise avec des services simulés. Les tests SQLite exercent les requêtes de retrait en mémoire. Les essais sur le poste installé et le téléphone restent nécessaires. Voir [la recette métier](../RECETTE_METIER.md).

- **API HTTP** (serveur `axum` exposé à la PWA mobile) : aucune route n'est
  testée (ni statut, ni format de réponse, ni CORS, ni authentification).
- **Commandes Tauri** (`#[tauri::command]`) : non testées en tant que telles ;
  seule la logique métier sous-jacente l'est, module par module.
- **Intégration import → profilage** : les tests Rust de `passerelle_profilage.rs` couvrent notamment le lot MEDJI, le rejeu et les annulations. Vérifier séparément les effets du parcours complet sur la base réseau et le journal.
- Vérifier la consultation de l’aide et sa trace sur le poste installé.
- **Téléchargement de la liste ONU** depuis `scsanctions.un.org` : non testé
  (seul le parseur l'est).
- **Contenu visuel des PDF** : seul l'en-tête `%PDF-` est vérifié.
- **Build et packaging** (`npm run build`, `tauri build`, installeur NSIS) :
  non exécutés en CI.

## 4. Limites connues et risques au premier lancement de la CI

1. **Tests de démonstration à chemin Windows codé en dur.** Sous Linux, la
   chaîne `C:\Users\VICTUS\...` n'est pas un chemin absolu : elle est traitée
   comme un unique nom de dossier relatif contenant des antislashs, créé dans
   `desktop/src-tauri/`. Les deux tests devraient donc passer en CI Linux, mais
   en laissant un dossier parasite. Sous Windows, sur un autre poste que celui
   du développeur, la création de `C:\Users\VICTUS` échouera faute de droits :
   ces deux tests échoueront. Correction recommandée : les marquer
   `#[ignore]` (à lancer explicitement avec `cargo test -- --ignored`) ou
   écrire dans `temp_dir()`.
2. **`--locked`** : si `Cargo.lock` n'est plus synchronisé avec
   `Cargo.toml`, `cargo test` échoue immédiatement. C'est voulu (le dépôt
   livré doit être reproductible).
3. **`npm ci`** échoue si `package-lock.json` n'est pas en phase avec
   `package.json`.
4. **`tsc --noEmit`** n'a jamais été lancé en CI : les options strictes
   (`strict`, `noUnusedLocals`, `noUnusedParameters`) peuvent révéler des
   erreurs non vues en développement (Vite ne vérifie pas les types en
   `npm run dev`).
5. **`frontendDist: "../dist"`** : `tauri::generate_context!()` lit
   `tauri.conf.json` à la compilation. Avec un simple `cargo test` (mode dev,
   `devUrl` défini), le dossier n'est normalement pas embarqué ; la CI crée
   malgré tout un `desktop/dist` vide par précaution.
6. **Durée** : la première compilation du backend (Tauri, printpdf, axum,
   SQLite bundled) prend plusieurs minutes ; les suivantes profitent du cache
   `Swatinem/rust-cache`.
