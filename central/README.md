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
| `donnees-demo.sql` | 4 alertes et 5 dossiers membres fictifs. Rejouable : remet le jeu à zéro. |
| `tests-roles.sql` | Vérifie les règles d'accès sous chaque rôle, puis annule tout (`rollback`). |

Tout est préfixé `vigie_` ; les scripts ne touchent à aucune autre table de
la base.

## Qui peut faire quoi (imposé par le serveur, pas par l'écran)

| | Front officer | Agent de conformité |
| --- | --- | --- |
| Alertes et dispositions | ne voit rien | lit, ouvre, prend des dispositions |
| Dossiers membres | voit tout, complète, transmet | ne voit que les dossiers transmis ; valide ou renvoie |
| Journal | ses propres actes | tout |

- L'application ne peut **rien écrire directement** dans les tables : chaque
  écriture passe par une fonction (`vigie_agir`, `vigie_transmettre_dossier`…)
  qui revérifie le rôle et inscrit l'acte au journal dans la même transaction.
- Le journal (`vigie_journal`) est en ajout seul : auteur, rôle, réseau,
  Coopec, agence, horodatage. Il enregistre aussi chaque consultation d'alerte.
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

1. Exécuter `schema.sql` puis `donnees-demo.sql` avec le rôle `postgres`
   (éditeur SQL de Supabase).
2. Créer un compte par personne, dans l'éditeur SQL :

   ```sql
   select public.vigie_admin_creer_compte(
     'prenom', 'NOM Prénom', 'front', 'Agence Dantokpa', 'un mot de passe long');
   ```

   Rôles : `front` ou `conformite`.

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
- Le desktop n'est pas branché sur cette base : il garde ses bases SQLite
  locales. Les alertes de la base centrale sont un jeu fictif, elles ne
  viennent pas des moteurs de détection.
- La fiche d'analyse et la déclaration CENTIF restent des brouillons locaux
  au téléphone.
- En mode central, la liaison avec l'API du poste (port 4737) est désactivée.
