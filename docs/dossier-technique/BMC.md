# Business Model Canvas, VIGIE-Coop

Pièce du dossier technique S12. Conventions : voir [README.md](README.md).

Ce canevas ne contient que ce que la documentation du dépôt permet
d'affirmer. Les blocs ou champs commerciaux (prix, coûts, volumes,
partenaires nommés) sont laissés **« À compléter par l'équipe »** : aucun
chiffre n'a été inventé. Chaque élément rempli indique sa source.

---

## 1. Segments de clients

| Segment | Rôle | Source |
|---|---|---|
| **Coopec / SFD** (coopératives d'épargne et de crédit, systèmes financiers décentralisés), d'abord au **Bénin** | Institution assujettie aux obligations LBC/FT/FP, acheteur | `README.md:3-5`, `README.md` §17 |
| **Agents de conformité** | Utilisateurs principaux : instruction des alertes, fiches d'analyse, déclarations CENTIF, sur desktop et mobile | `README.md:91-97` |
| **Front officers** (guichet) | Utilisateurs amont : complétude des dossiers clients, desktop uniquement | `README.md:98-104`, `desktop/src/auth.ts:12` |
| Extension possible : SFD des autres pays de l'UEMOA | Paramétrage national à isoler (identifiant, gabarits CENTIF) | `README.md` §17 |

Taille du marché adressable, nombre de Coopec visées, segment prioritaire (petite ou grande Coopec, réseau faîtier) : **À compléter par l'équipe**.

## 2. Proposition de valeur

Éléments tirés de la documentation :

- **Détecter les signaux faibles** qu'une transaction isolée ne montre pas : fractionnement, comptes mules, mandataires communs, cumul par personne sur plusieurs comptes (`README_PITCH_DEMO.md:16-20`, `README.md` §7.4). Le cumul consolidé est [Vérifié code] (`lib.rs:303-314`, `profilage.rs:1085`).
- **Explicabilité** : chaque alerte cite ses faits, aucun modèle boîte noire dans la détection (`README.md:118-122`). Le catalogue distingue obligation légale et indicateur de risque ; un test l'impose (`catalogue.rs:1105`).
- **Souveraineté et fonctionnement local** : bases SQLite locales, IA locale via Ollama, aucun envoi vers le cloud (`README_PITCH_DEMO.md:31-32`, `assistant/ollama.rs:189-203`).
- **Décision humaine, jamais de blocage automatique** (`README.md:115-117`).
- **Gain de temps documentaire** : fiche d'analyse FECECAM et déclaration CENTIF pré-remplies, PDF générés localement (`README.md` §7.8-7.9).
- **Adapté aux petites structures** : import CSV/Excel quand il n'y a pas d'API core banking (`README_PITCH_DEMO.md:423-432`). Réserve : l'import n'alimente pas encore la détection, voir `ECARTS.md`.
- **Matériel modeste** : PC à 2 cœurs et 4 Go de RAM, sans GPU (`config/performance.yaml:28-36`). C'est un objectif de conception, non mesuré.

Gain quantifié (temps d'instruction, taux de faux positifs, coût évité) : **À compléter par l'équipe** (aucune mesure dans le dépôt).

## 3. Canaux

- Livraison technique : application desktop Windows (installateur NSIS configuré, `tauri.conf.json` `bundle.targets`, non publié) et PWA mobile (`README.md` §4).
- Canaux d'acquisition et de distribution (vente directe, faîtières, intégrateurs, régulateur, hackathon CIF) : **À compléter par l'équipe**.

## 4. Relations clients

- Ce que la doc permet de dire : installation locale sur le poste de chaque agence (`README.md` §8), pas de service en ligne à maintenir côté éditeur.
- Mode de relation (formation, support, maintenance des listes ONU/GAFI/PPE, mises à jour réglementaires) : **À compléter par l'équipe**. À noter : la mise à jour des listes est aujourd'hui manuelle (`README.md` §16), ce qui appelle un service récurrent.

## 5. Sources de revenus

**À compléter par l'équipe** : modèle (licence par agence, abonnement, forfait de déploiement, support, mise à jour réglementaire), prix, volumes. Rien dans le dépôt ne renseigne ce bloc.

## 6. Ressources clés

- Code et savoir-faire : backend Rust (13 modules), moteurs de détection, catalogue de 54 règles et 8 scénarios avec fondements légaux (`catalogue.rs`), gabarits FECECAM et CENTIF (`fiche_analyse.rs`, `declaration_soupcon.rs`). [Vérifié code]
- Référentiels : liste consolidée ONU embarquée (`desktop/src-tauri/assets/liste-onu-consolidee.xml`), seuils réglementaires UMOA (`profilage.rs:151-160`). [Vérifié code]
- Modèles d'IA ouverts : `gemma3:4b`, `llama3.2:3b`, soumis à leurs licences propres (`README.md` §18).
- Équipe (composition, compétences) : **À compléter par l'équipe** (`README.md` §18 : « Équipe : à compléter »).

## 7. Activités clés

- Maintenir les moteurs de détection et le catalogue (27 règles planifiées, 17 partielles, `backlog.md:155-156`).
- Veille réglementaire et mise à jour des listes (ONU, GAFI, PPE nationale) (`backlog.md:130-132`).
- Déploiement et paramétrage par Coopec, puis par pays UEMOA (`README.md` §17).
- Sécurisation avant déploiement réel (API, chiffrement, sauvegarde, `backlog.md:90-102`).
- Plan commercial et accompagnement : **À compléter par l'équipe**.

## 8. Partenaires clés

Acteurs institutionnels cités par le projet, sans qu'un partenariat soit établi par le dépôt :

- **CENTIF-Bénin** : destinataire des déclarations (`declaration_soupcon.rs`).
- **FECECAM-Bénin (DGRC)** : son gabarit de fiche d'analyse est reproduit (`README.md` §7.8).
- **CIF / DigiCoop-WA+** : organisateur du hackathon.
- Éditeurs de core banking des SFD (intégration) ; service séparé `identification-module` (contrat `RetourModuleAvalDto`, `lib.rs:216-230`).

Partenariats réellement engagés (lettres d'intention, Coopec pilote, intégrateur) : **À compléter par l'équipe**.

## 9. Structure de coûts

Postes que l'architecture rend prévisibles, sans montant :

- Développement et maintenance logicielle.
- Veille et mise à jour réglementaire.
- Déploiement sur site, formation, support.
- Aucun coût d'hébergement cloud ni d'API d'IA payante, par construction : stockage et IA locaux (`README.md` §2). [Vérifié code] pour l'IA en boucle locale.
- Coûts côté client : poste Windows existant ; l'assistant IA demande un poste capable de faire tourner Ollama.

Montants, coût de déploiement par agence, seuil de rentabilité : **À compléter par l'équipe**.

---

## Statut de la pièce

| Bloc | Statut |
|---|---|
| 1 Segments | Rempli (taille de marché à compléter) |
| 2 Proposition de valeur | Rempli (gains chiffrés à compléter) |
| 3 Canaux | Partiel |
| 4 Relations clients | Partiel |
| 5 Revenus | **À compléter par l'équipe** |
| 6 Ressources clés | Rempli (équipe à compléter) |
| 7 Activités clés | Rempli |
| 8 Partenaires clés | Partiel (aucun partenariat engagé documenté) |
| 9 Coûts | Partiel (aucun montant) |
