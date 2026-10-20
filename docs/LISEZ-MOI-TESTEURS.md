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

Les deux comptes de démonstration (agent de conformité et front officer)
sont communiqués avec ce fichier par l'équipe ; ils sont aussi listés dans
`desktop/IDENTIFIANTS_DEMO.md` du dépôt.

## 3. Parcours conseillé

1. Se connecter en **agent de conformité**, ouvrir l'onglet **Alertes**.
2. Ouvrir l'alerte **MEDJI Constant** (cas **scénarisé** pour la
   démonstration), puis **Fiche d'Analyse de Soupçon**, retenir l'avis
   « Déclaration à la CENTIF », établir la **Déclaration de Soupçon** et
   l'exporter en PDF (enregistré dans `Documents\Vigie Coop\`).
3. Onglet **Profilage** : ouvrir **KOUASSI Bernard**, cas réellement calculé
   par le moteur (baseline, cumul consolidé sur deux comptes).
4. Onglets **Sanctions**, **Rapprochements**, **Règles Coopec**,
   **Catalogue** : écrans branchés sur le moteur.

## 4. À savoir

- L'écran **Assistant** (IA locale) affiche un message d'indisponibilité si
  Ollama n'est pas installé : c'est attendu, le reste fonctionne.
- Au démarrage, l'application ouvre un port réseau local (4737) destiné à
  l'application mobile : Windows peut demander l'autorisation du pare-feu.
  Il est possible de refuser pour ce test.
- Les données se trouvent dans `%APPDATA%\com.cif.vigiecoop\`. Les supprimer
  remet l'application dans son état de démonstration initial.
- Désinstaller : Paramètres Windows > Applications > VIGIE-Coop.

## 5. Signaler un problème

Indiquer : version de Windows, étape du parcours, message affiché, et si
possible une capture d'écran.
