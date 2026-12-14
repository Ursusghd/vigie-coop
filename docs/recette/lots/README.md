# Lots d'essai d'import

Quatre lots fictifs, tous construits de la même façon :

- `lot1`, `lot2` et `lot3` servent aux essais ;
- `lot_finale` est réservé à la démonstration.

Chaque lot a ses propres comptes et ses propres références, donc les lots ne se mélangent pas. Leurs comptes existent dans la base centrale, sauf le compte « inexistant » prévu pour l'essai 4.

Pour régénérer les fichiers à l'identique :

```
python docs/recette/lots/generer_lots.py
```

La commande régénère aussi `docs/recette/donnees/comptes_centraux_imports.sql`, qui crée les comptes dans la base centrale.

## Ordre d'import

Se connecter avec un compte de **conformité**, avec réseau. Puis, dans l'écran Import données :

| # | Fichier | Type | Résultat attendu |
|---|---------|------|------------------|
| 0 | `0_comptes.csv` | comptes | 73 comptes, 0 rejet |
| 1 | `1_comptes_mules.csv` | opérations | 19 lignes, 0 rejet. Dans la liste des alertes, alerte **critique** « compte mule possible : collecte et distribution » sur `Lx-MULE-01`, avec les règles M01, M02, M04 et M07 et le graphe du réseau. |
| 2 | `2_import_max.csv` | opérations | 10 000 lignes, 0 rejet (import en volume). Quelques montants inhabituels détectés, dont trois gros dépôts le 08/12/2026. |
| 3 | `3_seuil_journalier.csv` | opérations | 1 ligne, 0 rejet. Sur `Lx-SEUIL-01`, cumul du jour de 12 000 000 FCFA : alerte « identification renforcée obligatoire avant exécution », catégorie « seuil réglementaire ». |
| 4 | `4_compte_inexistant.csv` | opérations | 1 ligne, **1 rejet** : « Compte Lx-INCONNU-01 absent de la base centrale : opération rejetée ». |

Les alertes partent vers la base centrale (liste des alertes, téléphones) dans les 30 secondes qui suivent l'import, tant qu'un agent de conformité est connecté avec réseau. Dans l'écran Profilage du poste, elles apparaissent tout de suite.

## Ce que montre le compte mule

Le 10/12/2026, six émetteurs versent chacun environ 400 000 FCFA sur le compte d'un étudiant (`Lx-MULE-01`), qui ne recevait jusque-là que de petits dépôts de sa famille.

Le lendemain, il reverse 95 % de cette somme à cinq bénéficiaires dont les comptes ont été ouverts récemment. Chacun retire l'argent au guichet dans les deux heures.

Ce scénario déclenche quatre règles :

- **M01** : convergence d'émetteurs ;
- **M02** : dispersion vers des bénéficiaires ;
- **M04** : les fonds ne s'arrêtent pas sur le compte ;
- **M07** : retrait rapide par les bénéficiaires.
