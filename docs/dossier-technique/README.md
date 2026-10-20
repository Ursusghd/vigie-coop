# Dossier technique VIGIE-Coop (exigence CIF S12)

Exigence du socle CIF : « S12 Dossier technique : architecture, API, BMC et
TRL à jour ; écarts avec la candidature assumés par écrit. Preuve : dossier
remis. »

Ce dossier a été établi le 20 octobre 2026 en relisant le code du dépôt
(branche `sprint1/s12-dossier-technique`, dernier commit `d76829f`), et pas
seulement `README.md`, `README_PITCH_DEMO.md` et `backlog.md`. Les références
se lisent `chemin:ligne`, relatives à la racine du dépôt.

Convention utilisée dans toutes les pièces :

- **[Vérifié code]** : constaté dans le code source ou les migrations SQL, avec citation.
- **[Affirmé doc]** : affirmé par `README.md` / `README_PITCH_DEMO.md` / `backlog.md`, pas (ou pas encore) vérifié dans le code.
- **[Écart]** : la documentation affirme quelque chose que le code ne fait pas, ou autrement.

Aucun programme n'a été exécuté pour établir ce dossier (ni l'application ni
`cargo test`) : les constats portent sur la lecture du code.

## Sommaire et statut des pièces

| Pièce | Contenu | Statut |
|---|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Vue d'ensemble, diagramme, modules Rust, 4 bases SQLite, API 4737, assistant Ollama, mobile, trajet d'une donnée, choix techniques, limites connues | Rédigé, à relire par l'équipe |
| [TRL.md](TRL.md) | Niveau de maturité technologique (échelle 1-9), preuves, manques pour le niveau suivant | Rédigé : **TRL 4** retenu, à valider par l'équipe |
| [BMC.md](BMC.md) | Business Model Canvas en 9 blocs | **Partiel** : blocs techniques/usage remplis depuis la doc ; données commerciales « À compléter par l'équipe » |
| [ECARTS.md](ECARTS.md) | Grille S01 à S13 (état constaté, note 0/1/2, écart, action) et écarts assumés avec la candidature | Rédigé, notes estimées à confirmer |

## Pièces déjà existantes, réutilisées

| Document | Rôle | Remarque |
|---|---|---|
| `README.md` | Documentation technique et fonctionnelle (1 128 lignes) | Plusieurs affirmations contredites par le code, listées dans `ECARTS.md` |
| `README_PITCH_DEMO.md` | Script de pitch et de démonstration | Base de la section « Écarts avec la candidature » |
| `backlog.md` | État fait / à faire au 6 octobre 2026 | Globalement cohérent avec le code |
| `config/performance.yaml` | Budgets matériels et de performance | Document de conception : **non lu par le code** (voir ARCHITECTURE.md §6) |
| `config/assistant.yaml` | Configuration par défaut de l'assistant IA | Lu par le backend (`desktop/src-tauri/src/lib.rs:539-549`) |

## Trois constats majeurs à retenir

1. **Rôles sans session serveur** : le rôle (`actor.role`) est fourni par le frontend, qui l'a lu dans `sessionStorage` après une connexion contre deux comptes codés en dur (`desktop/src/auth.ts:11-14`). Le backend compare cette chaîne sans la vérifier (`desktop/src-tauri/src/reports.rs:59`, `network.rs:191`, `lib.rs:166`, `lib.rs:444`). Le README affirme le contraire (`README.md:878-880`).
2. **Import core banking sans effet sur la détection** : les transactions importées vont dans la base réseau (`network.rs:818`), alors que le profilage et les règles locales ne lisent que `profil_transactions`, alimentée uniquement par le jeu de démonstration (`profilage/demo.rs:78`, `lib.rs:404-411`).
3. **Alerte de démonstration factice** : l'alerte MEDJI Constant `al-011`, fil rouge de la démo, est codée en dur dans `desktop/src/data/mock.ts:26-45`, elle n'est pas produite par un moteur de détection.
