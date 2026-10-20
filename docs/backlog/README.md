# Backlog VIGIE-Coop (fichier Excel par module)

Réponse à l'exigence de la grille CIF « Backlog : fichier Excel par module
fonctionnel, suivi dans un tableau Kanban partagé »
(`Exigences_Techniques_Solutions_Laureates.pdf`, page 2).

État décrit : branche `integration/sprint1`, commit `baa680f` (21/10/2026).

## Contenu de `VIGIE-Coop_backlog.xlsx`

| Feuille | Contenu |
|---|---|
| **Synthèse CIF** (première feuille) | S01 à S13 : note estimée 0/1/2, justification avec fichier cité, prochaine action ; ligne de total (formule `SOMME`, sur 26). A01 à A10 : note qualitative (Absente / Partielle / Conforme). |
| Authentification et rôles, Journal d'audit, Criblage sanctions et listes, PPE, Rapprochement d'identités, Profilage comportemental, Règles locales, Catalogue de détection, Import core banking, Rapports et déclarations PDF, Assistant IA local, API mobile et PWA, Livraison et CI, Documentation | Une feuille par module, une ligne par récit ou tâche. |

Colonnes des feuilles module : `ID`, `Exigence CIF` (code S ou A, ou
« Charte »), `Récit utilisateur ou tâche`, `Critère d'acceptation`,
`Priorité` (Haute / Moyenne / Basse), `Statut` (Fait / En cours / À faire),
`Sprint`, `Preuve (fichier ou commit)`, `Responsable` (vide, à remplir par
l'équipe). Ligne d'en-tête en gras, figée, avec filtre automatique.

Conventions de la colonne `Sprint` :

- **Avant reprise** : existait dans le dépôt avant le Sprint 1 (commit `d76829f` et antérieurs) ;
- **Sprint 1** : branches `sprint1/*` et `correctifs/*` fusionnées dans `integration/sprint1` ;
- **Sprint 2** : commits `7980a0e` (installateur), `e479b10` et `1c2fcaf` (S03), `af72cdf` (S11), `baa680f` (A05), et travaux en cours sur d'autres branches ;
- **Sprint 3 (proposé)** : priorités suggérées, à confirmer par l'équipe ;
- **À planifier** : non affecté.

Le statut **En cours** signale un travail mené sur une autre branche, non
encore fusionné dans `integration/sprint1` : il n'est donc pas vérifiable
dans le code de cette branche.

Les notes sont **estimées par l'équipe** à partir de la lecture du code ;
elles ne préjugent pas de l'évaluation du jury. La justification détaillée
est dans `docs/dossier-technique/ECARTS.md`, qui fait foi en cas de
divergence.

## Régénérer le fichier

Le fichier est produit par `generer_backlog.py`, avec la seule bibliothèque
standard de Python 3 (aucune dépendance, pas d'`openpyxl`) :

```bash
python3 -I docs/backlog/generer_backlog.py
```

Le script écrit `VIGIE-Coop_backlog.xlsx` à côté de lui, puis le relit
(dézippage et analyse de chaque fichier XML) et affiche le nombre de lignes
par feuille et le total estimé sur 26. Il échoue si un ID est en double, si
une priorité ou un statut n'est pas l'une des valeurs prévues, ou si un nom
de feuille est invalide pour Excel.

Pour modifier le backlog : éditer les listes `SYNTHESE` et `MODULES` en tête
du script, relancer, et versionner le script **et** le `.xlsx`. Ne pas
modifier le `.xlsx` à la main : la prochaine régénération écraserait les
changements. Si l'équipe préfère tenir le Kanban dans Excel ou dans un
tableau partagé, faire de ce fichier le point de départ et cesser alors de le
régénérer.
