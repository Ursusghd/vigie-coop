# Poste VIGIE-Coop : continuer sans réseau

Date : 13 décembre 2026. Approuvé par l'équipe (« yes go »).

## Pourquoi

La base centrale reste Supabase, en ligne. Mais une coupure de réseau ne doit
plus interrompre le travail sur le poste : pas de message « connexion
coupée », pas d'écran qui tombe en erreur. Les imports et tout ce qui est
calculé sur le poste continuent ; seules les fonctions qui ont besoin
d'Internet s'arrêtent. Au retour du réseau, tout se synchronise seul.

## Buts

1. **Connexion automatique, un seul écran.** En ligne : mot de passe puis
   code à 6 chiffres, comme aujourd'hui. Hors ligne : mot de passe vérifié
   sur le poste, si la dernière connexion complète (avec code) sur ce poste
   date de moins de 7 jours. Au retour du réseau, la session centrale reprend
   seule (jeton de renouvellement gardé), sans retaper le code.
2. **Lecture hors ligne.** Chaque lecture de la base centrale (alertes,
   dossiers, clients, fiche client, pièces, PPE, graphe d'une alerte) est
   gardée sur le poste ; hors ligne, la dernière copie est servie, avec une
   mention grise « données du JJ/MM à HHhMM ».
3. **Écriture hors ligne.** Les appels qui modifient la base centrale
   (dispositions sur alerte, y compris à effet réel, compléments et
   transmission de dossier, décision sur un dossier, renouvellement de
   pièce, décision PPE) partent dans une file sur le poste, marqués « en
   attente d'envoi », et sont envoyés dans l'ordre au retour du réseau avec
   leur heure réelle. Décision de l'équipe : les dispositions à effet réel
   (gel, suspension) sont elles aussi mises en file.
4. **Ce qui reste local marche toujours** : import core banking, profilage,
   règles, liste ONU embarquée, rapprochements, fiche d'analyse,
   déclaration PDF, assistant IA local, journal.
5. **Ce qui exige Internet** (robot et listes PPE en ligne, mise à jour ONU
   depuis Internet, administration des comptes, rapport d'activité central)
   est grisé avec « nécessite Internet », sans message d'erreur.
6. **Barre d'état** : plus de « Base centrale injoignable ». Au plus
   « N actions en attente d'envoi ».

## Non-buts

- Remplacer Supabase ou l'héberger en local.
- Le téléphone : il a déjà sa file d'attente ; même traitement plus tard.
- Résoudre des conflits fins : la base revérifie chaque acte à l'envoi ;
  un acte refusé (dossier déjà validé, disposition déjà prise) est retiré de
  la file et signalé dans la barre d'état et au journal.

## Contraintes

- Révision technique le 14 décembre à 11h15 : changement concentré dans le
  backend Rust, écrans touchés au minimum.
- Sécurité : empreinte du mot de passe (PBKDF2, comme les comptes locaux)
  et jeton de renouvellement rangés dans la base des comptes, chiffrée par
  SQLCipher dans l'installateur. Le cache des lectures va dans une base du
  poste, chiffrée de même.
- Séparation des tâches inchangée : la file revérifie le rôle au moment de
  l'acte, la base le revérifie à l'envoi.

## Approches

- **Retenue : copie locale et file dans le backend Rust.** `central_lire`
  et `central_appeler` deviennent « réseau d'abord, poste ensuite » ; les
  écrans ne changent presque pas.
- Écartée : héberger Supabase en local (Docker) ; c'est une autre demande.
- Écartée : faire tenir le cache aux écrans TypeScript ; chaque écran serait
  à reprendre, et le cache ne serait pas chiffré.

## Conception

- `cache_central.rs` (nouveau) : tables `lectures (cle, valeur, le)` et
  `file (id, identifiant, fonction, parametres, le, libelle)` dans
  `vigie-coop-central-cache.sqlite`, ouverte par `base::ouvrir`.
- `central_lire` : en ligne, lit, garde, renvoie `{donnees, le, horsLigne:
  false}` ; échec réseau : renvoie la copie `{…, horsLigne: true}`.
- `central_appeler` : fonction d'écriture et réseau absent (ou erreur
  réseau) : mise en file, réponse `{enAttente: true}`. Fonctions de lecture
  (`vigie_client`, `vigie_liste_clients`, `vigie_pieces`, `vigie_ppe_liste`,
  `vigie_reseau`…) : même cache que `central_lire`, clé = fonction +
  paramètres.
- `suivre_centrale` : au retour du réseau, renouvelle la session avec le
  jeton gardé, vide la file dans l'ordre, puis reprend l'analyse automatique.
- Connexion : `central.rs` garde jeton de renouvellement et profil après une
  connexion complète ; `auth.rs` garde l'empreinte du mot de passe central
  et la date de la dernière connexion avec code ; `se_connecter_central`
  essaie le réseau puis, sur erreur réseau seulement, la vérification
  locale.
- Écrans : le wrapper `invoke` de `central-api.ts` déballe `{donnees}` et
  publie la date de copie ; un bandeau gris discret l'affiche. Les boutons
  des fonctions « Internet » se grisent hors ligne.

## Laissé au constructeur

Noms exacts, format des messages, emplacement du bandeau gris.
