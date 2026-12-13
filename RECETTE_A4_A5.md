# VIGIE-Coop — Installation, A4 et A5

**13 décembre 2026 · Modifications locales · Recette avant présentation**

Les cases cochées correspondent à des vérifications exécutées. Les cases ouvertes demandent encore une observation sur une installation ou un appareil. Complément de [la feuille de route](ROADMAP.md) et du [premier lot métier](RECETTE_METIER.md).

## Avant de mettre à jour les appareils

- [ ] Sur les anciens téléphones, vérifier que les files ont été envoyées. Les anciens appels ne transportent aucune version de dossier.
- [ ] Sur une centrale de recette, appliquer [central/conflits.sql](central/conflits.sql) **avant de distribuer les deux nouveaux clients**. La base doit déjà disposer des scripts de [mise en place](central/README.md), notamment PPE. Sur une base existante, appliquer uniquement la migration manquante. Les nouveaux clients utilisent la fonction `vigie_saisir_dossier`. Sans elle, la saisie centrale échoue.
- [ ] Mettre à jour tous les clients ensemble. Les anciens appels restent disponibles pour compatibilité et ne protègent pas contre un écrasement par un ancien client.
- [ ] Tester avec des données fictives et deux comptes front distincts. Prévoir aussi un compte conformité et un administrateur. Conserver les captures, le CSV et le journal de recette sans données réelles.
- [ ] Installer et lancer le paquet du poste et la version du téléphone destinés au jury. Aucun déploiement sur la centrale réelle ni installation sur appareil n’a été effectué ici.

## A4 — Performance et explication

Dans la session conformité, ouvrir **Performance du moteur**. Le poste rejoue les flux sur une base SQLite en mémoire. Il ne lit aucun compte réel. Le CSV reprend les mesures et les verdicts par observation.

| Méthode | VP | FP | VN | FN | Précision | Rappel | F1 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Profilage comportemental seul | 4 | 0 | 70 | 2 | 100 % | 66,7 % | 80 % |
| Dépôt individuel ≥ 500 000 FCFA | 2 | 3 | 67 | 4 | 40 % | 33,3 % | 36,4 % |
| Profilage, règles réglementaires et réseau | 6 | 0 | 70 | 0 | 100 % | 100 % | 100 % |

**Périmètre.** Le [SQL enrichi](central/donnees-enrichies.sql) décrit cinq anomalies individuelles et un réseau de six comptes pour les 15 particuliers. Sur 1 439 opérations historiques et récentes, la mesure retient les journées actives de novembre 2026. Les mouvements de P010 à P015 des 25 et 26 novembre constituent une seule observation. Les 70 autres observations, dont les cotisations de tontine, sont présumées ordinaires pour ce test de flux. Le jeu exclut les entreprises, les mandats I02 et les rapprochements de noms PPE. Les 76 observations sont celles vérifiées en UTC. Le premier calcul provisoire sur 80 observations est remplacé.

**Lecture.** VP et VN sont les décisions correctes. FP désigne une fausse alerte et FN un cas manqué. La précision vaut VP / (VP + FP), le rappel VP / (VP + FN) et le F1 vaut 2 VP / (2 VP + FP + FN). Le score combiné de 100 % concerne uniquement ces six scénarios fictifs. Il ne prédit ni la performance en production ni la note du jury.

- [x] Comparer les 15 clients et les 1 439 opérations du [jeu embarqué](desktop/src-tauri/assets/evaluation.json) au SQL exécuté dans PostgreSQL en UTC. Aucune différence.
- [x] Vérifier les trois matrices dans le moteur Rust et les formules côté interface, y compris les divisions par zéro.
- [ ] Ouvrir l’écran deux fois et vérifier les 76 observations. Exporter en CSV et ouvrir le chemin indiqué dans Documents/Vigie Coop/Rapports alertes. Vérifier les accents, les trois lignes de synthèse et le détail.
- [ ] Montrer P004 le 18 novembre. Les sept dépôts sont tous sous 500 000 FCFA. Retrouver le dépassement du cumul personnel. Montrer ensuite les deux cas manqués par le profilage seul et les trois faux positifs du seuil fixe.
- [ ] Relancer l’analyse centrale et ouvrir une alerte comportementale récente. Lire sa période, la médiane, le seuil, le montant observé, la confiance et le verdict du seuil fixe. Vérifier le cumul du jour lorsqu’il intervient. Les anciens dossiers décidés conservent leur historique. La centrale limite les motifs et leur longueur.
- [x] Historique constant à 100 000 FCFA. Vérifier la confiance faible, aucun signal pour 100 001 ou 120 000 et une alerte à 120 001. Si l’IQR est nul, une marge de 20 % remplace la formule Q3 + 3 × IQR. Même principe pour le cumul quotidien.
- [x] Saisonnalité. La caisse fictive produit la référence T3 pour HOUNTONDJI. Le moteur choisit le même trimestre sur l’historique d’apprentissage si au moins dix opérations sont disponibles et si la profession évoque une activité saisonnière ou agricole. Sinon il conserve le profil global. Cette sélection par mots-clés reste à calibrer.
- [x] M09 testé dans le module réseau de l’analyse centrale. Il faut un mouvement antérieur, six mois calendaires d’inactivité, une reprise dans les 90 derniers jours du lot et au moins 1 000 000 FCFA de flux sur les 30 premiers jours de reprise. Ces valeurs sont des paramètres métier retenus pour la démo.
- [ ] Vérifier M09 dans la file centrale avec un compte de recette, puis un témoin sans mouvement antérieur. Le simple import CSV du poste ne lance pas l’analyse des réseaux centraux.

## Installation et état du poste

- [x] Contrôler côté Rust le refus d’un secret court et d’un rattachement incomplet, le rôle du premier compte, l’impossibilité de recréer un administrateur et la création de l’agent.
- [ ] Sur un profil système vierge, conserver `VIGIE_DONNEES_DEMO=0` à chaque lancement. Cette option ne supprime aucune ancienne donnée. Choisir la connexion locale si la centrale est configurée. Refuser 11 caractères et deux mots de passe différents. Accepter 12 caractères, avec nom, identifiant, réseau, caisse et agence renseignés.
- [ ] Dans **Comptes**, créer un agent de conformité, se déconnecter et ouvrir sa session. Vérifier que l’administrateur ne peut pas instruire les alertes. Redémarrer et confirmer que l’assistant de création initiale ne revient plus.
- [ ] Dans **À propos / état**, comparer version du logiciel, version du schéma de profilage et moteur SQLite. Contrôler centrale, actes en attente, écoute de l’API sur le port 4737 et portée locale ou réseau. L’écoute ne garantit pas la traversée du pare-feu. Vérifier depuis le téléphone appairé. Voir aussi [le test de lecture](scripts/verifier-api-locale.py).
- [ ] Vérifier la date des sources locales et, avec un compte conformité central, les dernières lectures et réussites PPE. Une source sans succès doit rester identifiable.

## Identité, sanctions, PPE et aide locale

- [x] Annulation testée sur un lien confirmé, avec refus du motif vide et d’une seconde annulation. Le lien repasse en examen. Le poste reconstruit les groupes et applique la consolidation dans une transaction de profilage.
- [ ] Dans **Rapprochements**, confirmer une paire fictive puis annuler avec un motif. Vérifier le calcul des groupes, les autres liens et le journal local. Si un autre chemin confirmé relie les deux personnes, elles restent consolidées.
- [x] ONU. Vérifier le rejet automatique d’un XML invalide et d’une version antérieure. Vérifier l’avertissement au huitième jour depuis la publication, indépendamment de la dernière synchronisation.
- [ ] Démarrer avec réseau puis hors ligne. Contrôler la source [Conseil de sécurité de l’ONU](https://scsanctions.un.org/resources/xml/en/consolidated.xml), la date permanente et la dernière tentative. Le poste vérifie au démarrage, puis toutes les 24 h si ouvert, avec nouvelle tentative après 1 h en cas d’échec. L’import XML manuel reste accessible. Vérifier aussi la conservation de la précédente liste pendant une panne.
- [x] PPE locale. Tester le conjoint déclaré dans les deux sens au rang 2, avec priorité sur les autres liens familiaux.
- [ ] Contrôler la justification du rang dans la fiche de criblage, puis le circuit humain de décision. Le circuit central de déclaration familiale conserve sa propre logique.
- [x] Ollama, sa configuration et ses commandes ont été retirés du logiciel et des prérequis. L’aide utilise des conseils prédéfinis par catégorie. Aucun modèle ne reçoit de nom, de pièce, de téléphone, d’adresse, de numéro de compte ou de dossier. Seule la référence d’alerte est transmise à la commande locale de journalisation. Un échec du journal empêche l’affichage.
- [ ] Ouvrir deux fois **Aide à l’analyse** depuis une alerte, puis vérifier deux consultations dans le journal du poste avec auteur, heure et référence. Il n’y a plus de conversation libre ni de consultation séparée depuis une fiche client.

## A5 — Téléphone et opérations longues

- [x] Tester avec doubles le bandeau, la file par auteur, le quota de stockage, le retrait des copies et l’absence de renvoi automatique des conflits.
- [x] Tester dans PostgreSQL isolé deux agents écrivant successivement depuis la même version. La seconde écriture échoue. Un dossier incomplet ne peut pas être transmis et la saisie associée est annulée. Une transmission réussie verrouille le dossier. Authentification simulée.
- [ ] Ouvrir le même dossier sur deux appareils avec deux comptes front. Couper les réseaux après chargement, saisir deux valeurs différentes puis reconnecter A avant B. Vérifier le bandeau, le compteur et l’heure de synchronisation. Les contrôles de session seuls ne doivent pas avancer cette heure.
- [ ] Chez B, ouvrir **Saisie locale à comparer**. Vérifier la valeur centrale de A et celle de B, reporter les valeurs retenues, retirer explicitement la copie et sauvegarder. Vérifier qu’un autre dossier peut partir pendant le conflit. La protection concerne les dossiers membres. Elle ne fournit pas un cache complet pour ouvrir un dossier jamais chargé.
- [ ] Importer un fichier représentatif du plus gros lot prévu. Vérifier analyse, aperçu, validation et enregistrement, recalcul, journalisation. La commande Rust utilise une tâche de fond et un canal de progression par étape. Vérifier la réactivité pendant la lecture et le transfert initial, les rejets, puis le rejeu sans doublon. Relever la durée et la mémoire sur le poste cible.
- [ ] Déclencher une analyse, un export PDF et l’aide. Vérifier les messages d’attente et leur disparition après succès et erreur. Ouvrir les fichiers réellement produits.

## Vérifications reproductibles

- [x] Rust sur macOS, 160 réussites, aucun échec, 4 ignorés par la suite. Les deux essais centraux réels et les deux régénérations de PDF de démonstration restent hors de ce décompte.
- [x] 17 tests Node réussis, 2 tests SQLite réussis, calcul MEDJI vérifié, 31 tests du robot PPE réussis.
- [x] Compilations TypeScript et Vite réussies sur les deux applications, contrôle de syntaxe Bash et contrôle des différences Git.
- [ ] Recette visuelle, contrôle réseau réel ONU et centrale, création des paquets Windows et Android, installation et essai croisé sur les appareils du jury.

Depuis la racine, avec les dépendances du projet installées, exécuter les commandes suivantes. Les deux tests PostgreSQL utilisent PGlite dans un dossier temporaire et n’accèdent à aucune centrale distante.

```bash
python3 scripts/generer-evaluation.py
(cd desktop/src-tauri && cargo test --locked --offline)
(cd desktop && npm run build)
(cd mobile && npm run build)
node --test desktop/tests/*.test.cjs mobile/tests/*.test.cjs
python3 scripts/test-profilage-sql.py
python3 scripts/verifier-medji.py
(cd robot-ppe && python3 -B -m unittest tests_extraction)
PG_TEST="$(mktemp -d)"
npm install --prefix "$PG_TEST" --ignore-scripts --no-audit --no-fund @electric-sql/pglite@0.6.3
NODE_PATH="$PG_TEST/node_modules" node scripts/test-evaluation.cjs
NODE_PATH="$PG_TEST/node_modules" node scripts/test-conflits.cjs
bash -n scripts/verifier-prerequis.sh
git diff --check
```

Les seuils de démonstration et la durée de péremption sont des choix techniques à valider avec le métier. Les anciens documents de conception peuvent encore décrire l’assistant historique. Le [guide de démonstration](README_PITCH_DEMO.md) et cette recette décrivent la version actuelle.
