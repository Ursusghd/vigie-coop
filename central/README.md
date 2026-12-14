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
| `liaison.sql` | Liaison avec les tables bancaires du projet (`companies`, `accounts`, `transactions`, `aml_alerts`, `kyc_documents`, `account_mandates`…) : fiches clients, pièces, échanges avec le moteur de détection. Rejouable. |
| `ppe.sql` | Circuit des personnes politiquement exposées : question PPE du dossier d'ouverture, référentiel des 11 fonctions (loi 2024-01, art. 2 pt 41), cas détectés avec alerte, décision de la conformité, réévaluation à 3 ans. Rejouable. |
| `administration.sql` | Une session par compte et par type d'appareil, gestion des comptes et rapport d'activité pour le superadmin, famille de chaque alerte. Rejouable. |
| `donnees-enrichies.sql` | Données fictives ajoutées : 18 mois d'opérations, 15 membres particuliers, cas à détecter. Rejouable. |
| `ppe-listes.sql` | Listes officielles de PPE : pays surveillés (UEMOA et institutions régionales d'office), sources, personnes lues chaque jour par le robot (`robot-ppe/`), base libre Wikidata, base ouverte OpenSanctions (activable), comparaison aux membres et bénéficiaires effectifs. À rejouer après `ppe.sql`. Rejouable. |
| `conflits.sql` | Obligatoire avant la mise à jour des postes et téléphones. La fonction `vigie_saisir_dossier` vérifie la version puis enregistre et transmet dans une transaction. Vider les anciennes files avant la bascule. |
| `personnes-morales.sql` | Dossier d'ouverture d'une personne morale (raison sociale, forme juridique, RCCM, représentant légal, statuts vus) et de ses bénéficiaires effectifs (loi 2024-01, art. 2) ; à la validation, le client est créé avec ses bénéficiaires, comparés ensuite aux listes PPE. À jouer après `ppe.sql`. Rejouable. |
| `reseaux.sql` | Séparation des données entre réseaux : chaque client, alerte et dossier est rattaché à un réseau ; règles d'accès restrictives, garde-fous d'écriture par déclencheur, fonctions de lecture filtrées, réglages (seuils, délais) par réseau. **À jouer en dernier**, et à rejouer après tout nouveau passage de `liaison.sql`, `ppe.sql` ou `ppe-listes.sql`. Rejouable. |
| `agences.sql` | Rattachement des comptes à une agence de la table bancaire `branches` : le superadmin choisit l'agence à la création (ou la change), un agent de conformité ne voit et ne traite que les dossiers des front officers de son agence ; alertes, profilage et PPE restent visibles par toute la conformité. **À jouer après `reseaux.sql`.** Rejouable. |
| `ppe-recherche.sql` | Recherche PPE rapide et tolérante aux fautes (formes phonétiques précalculées, comparaison native) : 1 à 2 s sur plus de 5 000 noms, sans coupure du serveur. À jouer après `ppe-listes.sql`. Rejouable. |
| `sessions.sql` | Un compte ne peut être ouvert que sur un seul poste et un seul téléphone, même hors ligne : connexion refusée ailleurs tant que la session n'est pas fermée, libérée par le superadmin (`vigie_sa_liberer`) ou sans nouvelles depuis 12 h. À jouer après `administration.sql` (en fin de liste). Rejouable. |
| `evaluation-ppe.sql` | Mesure de la comparaison des noms (précision, rappel, F1) sur 30 cas fictifs étiquetés, règle exacte contre règle actuelle. Lecture seule. |
| `donnees-demo.sql` | Remise à zéro avant une séance de test : alertes non lues, 5 dossiers membres, pièces. |
| `tests-roles.sql` | Vérifie les règles d'accès sous chaque rôle, puis annule tout (`rollback`). |

## Ordre de passage

`schema.sql` → `liaison.sql` → `ppe.sql` → `administration.sql` →
`ppe-listes.sql` → `ppe-recherche.sql` → `conflits.sql` → `personnes-morales.sql`
→ `reseaux.sql` → `agences.sql` → `sessions.sql` (ces trois-là toujours en
dernier), puis au besoin `donnees-enrichies.sql` et `donnees-demo.sql`.
Chaque script est rejouable ; `tests-roles.sql` se joue à part.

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
- Sur les données fournies, le moteur doit signaler exactement 8 comptes :
  Baobab Logistics, HOUÉDANOU, ASSIBA, YAROUBA, TCHOKPO, BIOGOU, VIGNON
  (compte mule possible, avec son mandataire KOUDOGBO) et KPATINVO
  (mandataire commun à trois membres).
- **Mandataires (règle I02)** : `vigie_export_moteur` envoie aussi les
  procurations en cours (`account_mandates`). Une personne se reconnaît à
  sa pièce d'identité, même rattachée à plusieurs clients. Le moteur
  l'ajoute au graphe de tout réseau où elle a procuration (trait plein sans
  flèche sur le poste, pointillé sur le téléphone), signale le réseau comme
  coordonné dès qu'elle tient deux de ses comptes, et crée une alerte
  « lien avec des mandataires » quand elle a procuration sur les comptes de
  trois titulaires différents ou plus.
- **PPE** (`ppe.sql`) : le dossier d'ouverture pose la question PPE
  (obligatoire avant transmission). À la validation du dossier, la base
  examine la réponse et la fonction déclarée (même référentiel de 11
  fonctions que le poste) ; les clients déjà en base sont repris (membre
  marqué PPE, bénéficiaire effectif PPE). Chaque cas crée une ligne de
  `vigie_ppe` et une alerte « identification » (référence `AL-P…`). La
  conformité autorise la relation (origine du patrimoine et des fonds
  obligatoires, réévaluation à 3 ans) ou écarte la qualification (menu
  « PPE » du poste, `vigie_ppe_liste`, `vigie_decider_ppe`). Une PPE n'est
  jamais bloquée.
- **Listes officielles de PPE** (`ppe-listes.sql`, `robot-ppe/`) : la
  conformité coche les pays à surveiller (onglet PPE du poste,
  `vigie_ppe_surveiller_pays`) ; les huit pays de l'UEMOA et la zone
  « Institutions régionales » (code XU : BCEAO, BOAD, UEMOA, AMF-UMOA) le
  sont d'office, car la définition des PPE vient de la même loi uniforme
  LBC/FT dans les huit pays. Une fois par jour, le robot PPE (workflow
  GitHub « Robot PPE »), **sans IA ni API externe**, lit les sources
  officielles de ces pays (`robot-ppe/sources.py`) et dépose les listes
  (`vigie_robot_deposer`, réservé au jeton du robot dont seule l'empreinte
  est en base ; une longue liste arrive en lots de 500). Pour le Bénin :
  - pages lues directement : députés, Cour constitutionnelle ;
  - document scanné lu par OCR (Tesseract, sur la machine du robot) : le
    dernier décret « portant composition du Gouvernement », trouvé par la
    recherche du site du SGG (rien à changer au remaniement) ;
  - nominations : rubrique « Mesures individuelles » des comptes rendus du
    Conseil des ministres (environ deux ans) et titres des décrets
    « portant nomination de … en qualité de … », lus par des règles
    (`robot-ppe/extraction.py`, testées sur des lignes réelles dans
    `tests_extraction.py`) qui classent chaque fonction dans le référentiel
    des 11 fonctions ; les autres nominations (conseillers techniques,
    directeurs départementaux…) sont écartées. Liste cumulative : une
    personne nommée y reste.
  Pour le **Sénégal** : membres du Gouvernement (page de la Primature) et
  nominations des communiqués du Conseil des ministres ; **Côte d'Ivoire** et
  **Togo** : nominations des comptes rendus du Conseil des ministres (portail
  du Gouvernement ; site de la Présidence du Conseil). Les phrases « X, …,
  est nommé F, en remplacement de Y » donnent aussi l'**ancien titulaire**
  Y (« a exercé » : il reste une PPE). **BCEAO** : Gouverneur, lu sur la
  page officielle.
  - Base libre **Wikidata** (`robot-ppe/wikidata.py`, licence **CC0** :
    libre même pour l'usage réel, sans licence à acheter) : pour chaque pays
    ou zone surveillé, les personnes vivantes qui occupent ou ont occupé un
    poste classé dans les 11 fonctions (chefs d'État, ministres,
    parlementaires, hautes juridictions, ambassadeurs, officiers…), avec
    dates de naissance et autres noms, et **les membres de leur famille**
    (conjoint, enfants, parents, frères et sœurs). Lu par le moteur QLever
    (copie de Wikidata, sans clé), sinon par le service de Wikidata ;
    quatre requêtes par passage.
  - Base ouverte **OpenSanctions** (`robot-ppe/opensanctions.py`, réglage
    `vigie_ppe_regler`) : PPE du monde entier, avec dates de naissance et
    autres noms, gardées pour les pays surveillés. Licence CC BY-NC 4.0 :
    gratuite pour le test ; **avant l'usage réel, la CIF doit prendre une
    licence** (le contrôle des clients est un usage commercial selon
    OpenSanctions). Désactivée, ses données sont effacées.
  La base compare chaque nom aux membres et aux bénéficiaires effectifs :
  chaque mot du nom le plus court (deux au moins) doit se retrouver dans
  l'autre, à une faute de frappe près pour les mots de cinq lettres ou plus
  (`fuzzystrmatch`), avec au moins un mot identique ; les autres noms connus
  comptent ; une date de naissance connue des deux côtés écarte un homonyme
  né une autre année (`evaluation-ppe.sql` en mesure l'effet). Une
  correspondance crée un cas « À examiner » (chemin `liste_officielle`),
  rouvre un cas écarté, et s'ajoute au motif d'un cas existant (cinq indices
  détaillés au plus par passage). Un nouveau membre ou un nom corrigé est
  comparé à la fin de la transaction. Une personne absente de la nouvelle
  lecture est marquée « retirée » (ancienne PPE), sauf pour une liste
  cumulative et si la liste est anormalement courte (page cassée : rien
  n'est retiré, la source passe « en erreur »). Pays sans source branchée :
  seule OpenSanctions, si elle est activée.
- **Familles d'alertes** : colonne calculée `famille` (`vigie_famille`) :
  compte mule, réseau de blanchiment, lien avec des mandataires, seuil
  légal et fractionnement, pays à risque, identification (PPE, sanctions,
  pièces), comportement inhabituel. Même classement dans les applications
  (`desktop/src/familles.ts`, `mobile/src/familles.ts`), qui filtrent la
  file par famille.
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
| Comptes des agents | son profil | son profil | crée, suspend, réactive, supprime ; redonne un mot de passe ou un QR code |
| Rapport d'activité des agences | non | non | génère (chiffres seulement, sans nom de client) |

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
- **Une session par compte et par type d'appareil.** Juste après le code à
  6 chiffres, l'application appelle `vigie_ouvrir_session('poste')` ou
  `('telephone')`. La connexion la plus récente l'emporte : la session
  précédente du même type reçoit l'erreur `SESSION_REMPLACEE` à son appel
  suivant et revient à l'écran de connexion ; le remplacement est inscrit
  au journal (`session_remplacee`). Un même compte peut donc être ouvert
  sur un poste et un téléphone à la fois, jamais sur deux téléphones ni sur
  deux postes. `vigie_aal2()` contrôle cette session pour toutes les
  lectures et écritures.
  Le poste et le téléphone vérifient leur session toutes les 5 secondes
  (`vigie_session_valide`) : remplacée, il affiche « Vous avez été
  déconnecté », le conseil d'appeler le superadmin si ce n'est pas l'agent
  qui s'est connecté ailleurs, et un décompte de 30 secondes avant l'écran
  de connexion.
- **Gestion des comptes** (`vigie_sa_*`, superadmin) : motif obligatoire
  pour suspendre, réactiver ou supprimer, inscrit au journal ; le
  superadmin ne peut pas agir sur son propre compte. Suspendre ou supprimer
  ferme aussitôt toutes les sessions du compte. Un compte supprimé garde
  son profil (le journal et les dispositions le nomment) mais ne peut plus
  se connecter. Les applications redemandent le mot de passe du superadmin
  avant chaque acte.
- Un visiteur non connecté n'a accès à rien.
- **Double authentification obligatoire.** Le mot de passe seul ne donne
  accès qu'au profil du compte. Alertes, dossiers, journal et toutes les
  fonctions d'écriture exigent une session qui a validé un code à 6 chiffres
  (niveau « aal2 » du jeton Supabase, vérifié par `vigie_aal2()`). À la
  première connexion, l'application affiche un QR code à scanner avec une
  application d'authentification (Google Authenticator, Microsoft
  Authenticator, FreeOTP…).

## Mise en place

1. Exécuter `schema.sql`, `liaison.sql`, `donnees-enrichies.sql`,
   `administration.sql`, `ppe.sql`, `ppe-listes.sql`, `conflits.sql` puis `donnees-demo.sql` avec le rôle `postgres`
   (éditeur SQL de Supabase). **Attention** : à partir d'`administration.sql`,
   les applications d'une version antérieure ne peuvent plus lire la base
   (elles ne déclarent pas leur session) ; installez les nouvelles versions.
2. Créer un compte par personne, dans l'éditeur SQL :

   ```sql
   select public.vigie_admin_creer_compte(
     'prenom', 'NOM Prénom', 'front', 'Agence Dantokpa', 'Provisoire#2026');
   ```

   Mot de passe : 8 caractères au moins, dont une majuscule, une minuscule,
   un chiffre et un caractère spécial (`vigie__exiger_mot_de_passe`). Un
   compte créé avant cette règle avec un mot de passe qui ne la respecte pas
   doit en choisir un nouveau à sa prochaine connexion (poste et téléphone).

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
4. Robot PPE : créer un jeton (une longue chaîne aléatoire), garder son
   empreinte en base
   (`insert into vigie_robot_jetons (empreinte, nom) values (encode(sha256(convert_to('<jeton>', 'UTF8')), 'hex'), 'Robot PPE');`)
   et le jeton lui-même dans le secret `VIGIE_ROBOT_JETON` du dépôt GitHub.
   Aucune autre clé : pas d'IA externe. Le passage quotidien ne part que si le
   workflow `robot-ppe.yml` est sur la branche par défaut du dépôt ; sinon,
   le lancer à la main (Actions > Robot PPE > Run workflow).

## Secrets

L'application n'embarque que l'adresse du projet et la clé publique. Le mot
de passe de la base et les clés `service_role` / `secret` ne vont **ni dans
l'application, ni dans le dépôt** : ils ne servent qu'à l'administrateur pour
exécuter les scripts ci-dessus.
Le jeton du robot PPE est un secret du dépôt GitHub, jamais écrit dans un
fichier ; la base ne garde que l'empreinte du jeton, et
le jeton ne permet que de déposer des listes officielles.

## Limites connues

- Sans réseau, le mode central n'affiche rien (aucune donnée de la base n'est
  conservée sur le téléphone) ; le mode démonstration reste disponible.
  Ce qui est fait sans réseau attend sur l'appareil et part tout seul au
  retour du réseau : actes du journal (poste et téléphone), compléments et
  transmission d'un dossier membre (téléphone). La base date l'inscription
  à la réception ; la date réelle de l'acte est ajoutée à son détail. Une
  disposition sur une alerte n'est jamais mise en attente.
- Le poste vérifie la base toutes les 30 secondes (barre d'état). Au retour
  du réseau, puis toutes les 15 minutes, il relance seul l'analyse des
  opérations si un agent de conformité y est connecté avec son compte de la
  base centrale.
- Les pièces justificatives ne sont pas téléversées : le front officer
  atteste les avoir vues.
- Sur le poste, les alertes des règles locales de la Coopec et des imports de
  fichiers restent locales : elles ne sont pas déposées dans la file commune.
- Les opérations lues par le poste y sont copiées dans sa base de profilage,
  non chiffrée.
- La fiche d'analyse et la déclaration CENTIF restent des brouillons locaux
  au téléphone.
- En mode central, la liaison avec l'API du poste (port 4737) est désactivée.
