# Base centrale de test

Base PostgreSQL (projet Supabase) qui permet à plusieurs personnes d'utiliser
l'application mobile en même temps, chacune avec **son compte et son rôle** :
front officer ou agent de conformité. C'est un banc d'essai de l'hypothèse
« base centralisée » annoncée pour la sous-région, pas un choix d'hébergement
arrêté : celui-ci relève de la CIF (voir `docs/dossier-technique/ECARTS.md`,
A01 et A04).

**Données fictives uniquement.** Aucune donnée personnelle réelle ne doit y
être saisie (exigence S08) : la base est hébergée hors de l'institution.

## Ce qu'elle contient

| Fichier | Rôle |
| --- | --- |
| `schema.sql` | Tables `vigie_*`, règles d'accès par rôle, fonctions d'écriture, journal. Rejouable. |
| `liaison.sql` | Liaison avec les tables bancaires du projet (`companies`, `accounts`, `transactions`, `aml_alerts`, `kyc_documents`…) : fiches clients, pièces, échanges avec le moteur de détection. Rejouable. |
| `donnees-enrichies.sql` | Données fictives ajoutées : 18 mois d'opérations, 15 membres particuliers, cas à détecter. Rejouable. |
| `donnees-demo.sql` | Remise à zéro avant une séance de test : alertes non lues, 5 dossiers membres, pièces. |
| `tests-roles.sql` | Vérifie les règles d'accès sous chaque rôle, puis annule tout (`rollback`). |

## D'où viennent les données

Les 22 tables bancaires sont la source commune du téléphone et du poste.

```
companies, accounts, transactions ──> poste : moteur de profilage ──┐
aml_alerts ──(déclencheur)───────────────────────────────────────┐  │
                                                                 v  v
                              vigie_alertes : file commune <──> téléphones et postes
vigie_dossiers validé ──(déclencheur)──> companies + accounts (nouveau client)
```

- Les lignes d'origine ne sont jamais modifiées par les scripts. En test, un
  front officer peut renouveler une pièce expirée ; `donnees-demo.sql` la
  remet dans son état de départ.
- Un particulier est une ligne de `companies` (`legal_form` « Particulier »)
  complétée par `vigie_membres`. L'heure, le canal et le type d'une opération
  sont dans `vigie_operations`.
- Le moteur reçoit un dossier par compte courant en francs CFA. Les opérations en
  devises ne sont pas analysées. Il dépose **une alerte par compte**, dont les
  motifs se complètent à chaque analyse. L'analyse se lance à la première
  ouverture de la file sur un poste, ou par le bouton « Analyser les
  opérations » : aucun poste ouvert, aucune analyse.
- Sur les données fournies, le moteur doit signaler exactement 7 comptes :
  Baobab Logistics, HOUÉDANOU, ASSIBA, YAROUBA, TCHOKPO, BIOGOU et VIGNON
  (compte mule possible).
- **Réseaux de comptes** (`desktop/src-tauri/src/reseaux.rs`) : sur les 90
  derniers jours, le moteur cherche les comptes qui reçoivent de 5 personnes
  ou plus en 24 h, ou qui distribuent à 5 personnes ou plus, et au moins deux
  fois plus que leur maximum habituel (M01, M02). Il précise si l'argent
  ressort en 72 h (M04) et si les bénéficiaires le retirent en espèces (M07).
  Le graphe s'affiche dans l'alerte. Le poste le recalcule à chaque
  ouverture et le dépose avec l'alerte (`vigie_reseaux`) ; le téléphone lit ce
  dernier état par `vigie_reseau`, réservée à la conformité.
  Limites : un dépôt d'espèces n'a pas d'émetteur connu et n'est pas compté ;
  les chaînes de plusieurs relais et les circuits fermés ne sont pas
  cherchés ; les fichiers importés sur le poste ne sont pas concernés.

## Qui peut faire quoi (imposé par le serveur, pas par l'écran)

| | Front officer | Agent de conformité | Superadmin |
| --- | --- | --- | --- |
| Alertes et dispositions | ne voit rien | lit, ouvre, prend des dispositions | ne voit rien |
| Clients, comptes, opérations | ne voit rien | lit ; chaque fiche ouverte est journalisée | ne voit rien |
| Pièces des clients | voit et renouvelle | lit dans la fiche client | ne voit rien |
| Dossiers membres | voit tout, complète, transmet | ne voit que les dossiers transmis ; valide ou renvoie | ne voit rien |
| Journal des actions | ne voit rien | ne voit rien | lit tout |

- L'application ne peut **rien écrire directement** dans les tables : chaque
  écriture passe par une fonction (`vigie_agir`, `vigie_transmettre_dossier`…)
  qui revérifie le rôle et inscrit l'acte au journal dans la même transaction.
- Le journal (`vigie_journal`) est en ajout seul : auteur, rôle, réseau,
  Coopec, agence, horodatage. Il enregistre aussi chaque consultation d'alerte.
  Les actes que seule l'application connaît (connexion, déconnexion, import,
  export) y sont recopiés par `vigie_tracer`, avec leur origine (poste ou
  téléphone). Le superadmin le lit par `vigie_lire_journal`, sur le poste ou
  sur le téléphone. Un acte fait sans réseau, ou une connexion refusée, ne
  figure que dans le journal du poste.
- Celui qui complète un dossier ne peut pas le valider (séparation des tâches).
- Un visiteur non connecté n'a accès à rien.
- **Double authentification obligatoire.** Le mot de passe seul ne donne
  accès qu'au profil du compte. Alertes, dossiers, journal et toutes les
  fonctions d'écriture exigent une session qui a validé un code à 6 chiffres
  (niveau « aal2 » du jeton Supabase, vérifié par `vigie_aal2()`). À la
  première connexion, l'application affiche un QR code à scanner avec une
  application d'authentification (Google Authenticator, Microsoft
  Authenticator, FreeOTP…).

## Mise en place

1. Exécuter `schema.sql`, `liaison.sql`, `donnees-enrichies.sql` puis
   `donnees-demo.sql` avec le rôle `postgres` (éditeur SQL de Supabase).
2. Créer un compte par personne, dans l'éditeur SQL :

   ```sql
   select public.vigie_admin_creer_compte(
     'prenom', 'NOM Prénom', 'front', 'Agence Dantokpa', 'un mot de passe long');
   ```

   Rôles : `front`, `conformite` ou `superadmin`.

   Téléphone perdu ou application d'authentification réinstallée :

   ```sql
   select public.vigie_admin_reinitialiser_2fa('prenom');
   ```

   La personne enregistre un nouveau QR code à sa connexion suivante. Rejouer la commande sur un identifiant
   existant change son mot de passe, son rôle ou son agence. Les mots de passe
   ne s'écrivent nulle part dans le dépôt.
3. Sur le téléphone : écran de connexion, « Réglages de la base centrale »,
   saisir l'adresse du projet (`https://….supabase.co`) et sa **clé publique**
   (Supabase : Project Settings, API Keys, clé « anon » ou « publishable »).
   Ou les fournir à la construction : `mobile/.env.example`.

## Secrets

L'application n'embarque que l'adresse du projet et la clé publique. Le mot
de passe de la base et les clés `service_role` / `secret` ne vont **ni dans
l'application, ni dans le dépôt** : ils ne servent qu'à l'administrateur pour
exécuter les scripts ci-dessus.

## Limites connues

- Sans réseau, le mode central n'affiche rien (aucune donnée de la base n'est
  conservée sur le téléphone) ; le mode démonstration reste disponible.
- Les pièces justificatives ne sont pas téléversées : le front officer
  atteste les avoir vues.
- Sur le poste, les alertes des règles locales de la Coopec et des imports de
  fichiers restent locales : elles ne sont pas déposées dans la file commune.
- Les opérations lues par le poste y sont copiées dans sa base de profilage,
  non chiffrée.
- La fiche d'analyse et la déclaration CENTIF restent des brouillons locaux
  au téléphone.
- En mode central, la liaison avec l'API du poste (port 4737) est désactivée.
