# VIGIE-Coop : guide d'installation pour les testeurs

Version de test, données entièrement **fictives**. Durée : 5 minutes.

## 1. Installer

1. Récupérer le fichier `VIGIE-Coop_<version>_x64-setup.exe` (Windows 10 ou
   11, 64 bits).
2. Double-cliquer dessus. Aucun droit administrateur n'est demandé :
   l'application s'installe pour l'utilisateur courant.
3. **Windows peut afficher « Windows a protégé votre ordinateur »**
   (SmartScreen). C'est normal : l'installateur n'est pas encore signé
   numériquement. Cliquer sur **« Informations complémentaires »**, puis
   **« Exécuter quand même »**.
4. Si WebView2 (le moteur d'affichage de Windows) manque, l'installateur
   l'installe lui-même ; une connexion Internet est alors nécessaire.
5. Lancer **VIGIE-Coop** depuis le menu Démarrer.

## 2. Se connecter

Le mode démonstration est retiré (14 décembre 2026) : il n'y a plus de
comptes ni de données fictifs intégrés. Se connecter avec un compte
personnel de la base centrale (mot de passe puis code à 6 chiffres), créé
par le superadmin, puis importer les jeux de `docs/recette/donnees/`
(voir `docs/recette/PLAN_DE_TEST.md`).

## 3. Parcours conseillé

1. Se connecter en **agent de conformité**, ouvrir l'onglet **Alertes**.
2. Ouvrir l'alerte **MEDJI Constant** (cas **scénarisé** pour la
   démonstration), puis **Fiche d'Analyse de Soupçon**, retenir l'avis
   « Déclaration à la CENTIF », établir la **Déclaration de Soupçon** et
   l'exporter en PDF (enregistré dans le dossier privé de l'application, `%APPDATA%\com.cif.vigiecoop\Exports\` : le chemin exact s'affiche après l'export).
3. Onglet **Profilage** : ouvrir **KOUASSI Bernard**, cas réellement calculé
   par le moteur (baseline, cumul consolidé sur deux comptes).
4. Onglets **Sanctions**, **Rapprochements**, **Règles Coopec**,
   **Catalogue** : écrans branchés sur le moteur.

### Démonstration avec le vrai moteur

L'alerte MEDJI de l'étape 2 est scénarisée. Pour obtenir une alerte MEDJI
réellement calculée par le moteur de profilage (fichiers fournis dans le
dépôt, dossier `docs/exemples/`, ou joints à ce fichier par l'équipe) :

1. Onglet **Import données** : importer `medji_comptes.csv` dans
   « Nouveaux comptes », puis `medji_transactions.csv` dans « Transactions
   de la journée ». Résultat attendu du second import : 25 opérations
   transmises au profilage, 6 nouvelles alertes de profil.
2. Onglet **Profilage** : ouvrir **MEDJI Constant** ; les alertes
   « Cumul journalier hors baseline » portent sur sept dépôts du
   18/09/2026, chacun sous le seuil habituel du client, mais dont le cumul
   le dépasse largement.
3. Onglet **Alertes** : ces alertes figurent aussi dans la file, à côté de
   l'alerte scénarisée. Réimporter les mêmes fichiers ne crée aucun
   doublon (0 nouvelle alerte).

## 4. À savoir

- L’aide à l’analyse fonctionne sur le poste, sans modèle externe.
- Au démarrage, l'application ouvre un port réseau local (4737) destiné à
  l'application mobile : Windows peut demander l'autorisation du pare-feu.
  Il est possible de refuser pour ce test.
- Les données se trouvent dans `%APPDATA%\com.cif.vigiecoop\`. Les supprimer
  remet l'application dans son état de démonstration initial.
- Désinstaller : Paramètres Windows > Applications > VIGIE-Coop.

## 5. Signaler un problème

Indiquer : version de Windows, étape du parcours, message affiché, et si
possible une capture d'écran.
