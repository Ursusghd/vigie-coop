# Charte couleurs : VIGIE-Coop (desktop)

Ce document suit l'application des règles CIF suivantes :

- **03** : les couleurs viennent des jetons, aucune valeur n'est codée en dur ;
- **07** : le contraste atteint au moins 4,5:1.

La source unique des couleurs du client desktop est `desktop/src/styles/tokens.css`, chargé en premier par `desktop/src/main.ts`. Les autres feuilles (`base.css`, `layout.css`, `components.css`, `login.css`) n'utilisent plus que `var(--jeton)`.

## 1. État après la mise en conformité (sprint 1)

| Fichier | Couleurs littérales avant | Après |
|---|---|---|
| `desktop/src/styles/layout.css` | 5 (1 hex, 4 rgba) | 0 |
| `desktop/src/styles/components.css` | 11 (1 hex, 4 rgba, 6 valeurs de repli `var(--x, #hex)`) | 0 |
| `desktop/src/styles/base.css` | 0 | 0 |
| `desktop/src/styles/login.css` | 0 | 0 |

Au total, 16 littéraux ont été remplacés. Le rendu n'a pas changé, car chaque jeton a exactement la valeur qu'il remplace :

- les valeurs de repli `#fecaca`, `#dc2626` et `#b91c1c` étaient celles qui s'affichaient, puisque `--danger-200`, `--danger-600` et `--danger-700` n'existaient pas. Ces jetons sont maintenant créés avec ces valeurs ;
- les valeurs de repli `#fef2f2` et `#991b1b` ne s'affichaient jamais, car `--danger-50` et `--danger-800` étaient déjà définis. Elles ont été supprimées.

L'estimation initiale d'« environ 39 hex » comptait aussi les définitions de `tokens.css`, qui sont légitimes.

> **Anomalie relevée, non corrigée.** `components.css`, sélecteur `.source-health span`, utilise `var(--gray-600)`. Ce jeton n'existe pas. La déclaration est donc invalide au calcul et le texte hérite de la couleur de son parent. Définir `--gray-600` changerait le rendu : la décision revient au design. La correction la plus probable est `--gray-700` ou `--gray-500`.

## 2. Jetons de couleur

### Accent (bleu VIGIE)

| Jeton | Valeur | Usage |
|---|---|---|
| `--accent-h` / `--accent-s` | `213` / `78%` | Teinte et saturation de référence. Aucun usage actuellement. |
| `--accent-950` | `#061a3a` | Fond de la barre d'état et de la barre latérale, état actif du bouton primaire |
| `--accent-900` | `#08275a` | Titres et accents foncés |
| `--accent-800` | `#0a3478` | Survol du bouton primaire, filtre actif, lien actif de la barre latérale, badge « modérée » |
| `--accent-700` | `#0d469d` | Bouton primaire, `.lien`, badge « info » |
| `--accent-600` | `#135bbf` | Liens `<a>`, voyant d'avertissement |
| `--accent-500` | `#2072dd` | Bordure au survol des boutons |
| `--accent-200` | `#b9d7ff` | Bordures accentuées, voyant hors ligne |
| `--accent-100` | `#dbeaff` | Texte sur fond sombre, fonds de badges, `--border` |
| `--accent-50` | `#f3f8ff` | Fonds pâles, survols |

### Réseau (graphe)

| Jeton | Valeur | Usage |
|---|---|---|
| `--reseau-vif` | `#0b6bff` | Membres du réseau |
| `--reseau-vif-clair` | `#4f97ff` | Variante claire |
| `--reseau-vif-pale` | `#9cc6ff` | Variante pâle |
| `--reseau-fond` | `#e9f2ff` | Fond du graphe |

### États (alertes et décisions)

| Jeton | Valeur | Usage |
|---|---|---|
| `--success-700` | `#17734c` | Texte « exact » ou « implémenté » |
| `--success-100` | `#dff3e9` | Fond du verdict « exact » |
| `--success-50` | `#f2fbf6` | Fond du statut « implémenté » |
| `--warning-800` | `#8a4a04` | Texte et marqueur de sévérité « élevée » |
| `--warning-100` | `#ffe7bd` | Fond du badge « élevée » |
| `--warning-50` | `#fff8ec` | Fond des encarts d'avertissement |
| `--danger-800` | `#8f1d21` | Badge « critique », texte de risque et d'erreur |
| `--danger-700` | `#b91c1c` | **Nouveau.** Statut d'une source de données en alerte |
| `--danger-600` | `#dc2626` | **Nouveau.** Liseré gauche d'erreur (source en alerte, erreur de formulaire) |
| `--danger-200` | `#fecaca` | **Nouveau.** Bordure d'une source en alerte |
| `--danger-100` | `#ffd8d8` | Fond du verdict « différent » |
| `--danger-50` | `#fff3f3` | Fond d'erreur et d'échéance |
| `--statusbar-ok` | `#3fb27f` | **Nouveau.** Voyant « connecté » de la barre d'état |
| `--statusbar-alerte` | `#ffd9a8` | **Nouveau.** Texte d'alerte dans la barre d'état |

### Neutres bleutés et surfaces

| Jeton | Valeur | Usage |
|---|---|---|
| `--gray-950` | → `--accent-950` | Texte principal |
| `--gray-800` | `#12335f` | Texte fort, boutons par défaut |
| `--gray-700` | `#244872` | Texte courant secondaire |
| `--gray-500` | `#5e7fa8` | Métadonnées, libellés, légendes (83 usages) |
| `--gray-300` | `#a8c4e8` | Texte indicatif (placeholder), traits SVG inactifs |
| `--gray-200` | `#cfe0f6` | Bordures |
| `--gray-100` | `#e8f1ff` | Séparateurs |
| `--gray-50` | → `--accent-50` | Survol des lignes de tableau |
| `--white`, `--surface`, `--surface-raised` | `#ffffff` | Fonds |
| `--surface-fondu` | `rgba(251, 252, 253, 0)` | **Nouveau.** Départ transparent du dégradé de `.action-footer` |

### Voiles translucides (nouveaux)

| Jeton | Valeur | Usage |
|---|---|---|
| `--voile-clair-survol` | `rgba(255, 255, 255, 0.08)` | Survol d'un lien de la barre latérale |
| `--voile-clair-separateur` | `rgba(255, 255, 255, 0.18)` | Séparateurs de la barre latérale, `code` dans une bulle utilisateur |
| `--voile-clair-pastille` | `rgba(255, 255, 255, 0.22)` | Compteur d'un filtre actif |
| `--voile-modal` | `rgba(6, 26, 58, 0.55)` | Arrière-plan de la modale de verrouillage |

`--shadow-sm` et `--shadow-md` contiennent aussi `rgba(6, 26, 58, …)`, mais ils sont définis dans `tokens.css` et restent donc conformes.

`tokens.css` ne contient ni thème sombre ni media query. Aucune déclinaison n'a donc été ajoutée.

## 3. Contrastes WCAG (texte normal, seuil 4,5:1)

Le calcul utilise la luminance relative WCAG 2.x. Les voiles translucides sont composés sur leur fond réel avant le calcul.

| Paire | Texte | Fond | Ratio | Résultat |
|---|---|---|---|---|
| Texte principal | `--gray-950` | `--white` | 17,26:1 | OK |
| Texte fort | `--gray-800` | `--white` | 12,62:1 | OK |
| Texte courant secondaire | `--gray-700` | `--white` | 9,35:1 | OK |
| **Texte secondaire / métadonnées** | `--gray-500` | `--white` | **4,14:1** | **ÉCHEC** |
| **Texte secondaire sur fond pâle** (ex. `.catalogue-statut--hors_perimetre`) | `--gray-500` | `--accent-50` / `--gray-50` | **3,88:1** | **ÉCHEC** |
| **Texte secondaire sur `--gray-100`** (ex. `.verdict--absent`) | `--gray-500` | `--gray-100` | **3,64:1** | **ÉCHEC** |
| **Texte indicatif des champs** | `--gray-300` | `--white` | **1,79:1** | **ÉCHEC** |
| Lien `<a>` | `--accent-600` | `--white` | 6,41:1 | OK |
| Lien discret `.lien` | `--accent-700` | `--white` | 8,82:1 | OK |
| Lien discret au survol | `--accent-800` | `--white` | 11,83:1 | OK |
| Badge « critique » | `--white` | `--danger-800` | 8,88:1 | OK |
| Badge « élevée » / verdict « proche » | `--warning-800` | `--warning-100` | 5,69:1 | OK |
| Badge « modérée » | `--accent-800` | `--accent-100` | 9,70:1 | OK |
| Badge « info » | `--accent-700` | `--accent-50` | 8,27:1 | OK |
| Verdict « exact » | `--success-700` | `--success-100` | 5,05:1 | OK |
| Statut « implémenté » | `--success-700` | `--success-50` | 5,54:1 | OK |
| Statut « partiel » / encart d'avertissement | `--warning-800` | `--warning-50` | 6,50:1 | OK |
| Verdict « différent » | `--danger-800` | `--danger-100` | 6,79:1 | OK |
| Erreur de formulaire / échéance | `--danger-800` | `--danger-50` | 8,19:1 | OK |
| Statut d'une source en alerte | `--danger-700` | `--white` | 6,47:1 | OK |
| Bouton par défaut | `--gray-800` | `--white` | 12,62:1 | OK |
| Bouton par défaut au survol | `--gray-800` | `--accent-50` | 11,82:1 | OK |
| Bouton primaire | `--white` | `--accent-700` | 8,82:1 | OK |
| Bouton primaire au survol | `--white` | `--accent-800` | 11,83:1 | OK |
| Bouton primaire désactivé | `--gray-500` | `--gray-200` | 3,08:1 | Exempté* |
| Filtre inactif / actif | `--gray-700` sur `--white` / `--white` sur `--accent-800` | | 9,35 / 11,83:1 | OK |
| Compteur d'un filtre actif | `--white` | `--voile-clair-pastille` sur `--accent-800` (≈ `#406196`) | 6,23:1 | OK |
| Barre d'état / barre latérale | `--accent-100` | `--accent-950` | 14,16:1 | OK |
| Alerte dans la barre d'état | `--statusbar-alerte` | `--accent-950` | 12,94:1 | OK |
| Lien de la barre latérale au survol | `--white` | `--voile-clair-survol` sur `--accent-950` (≈ `#1a2c4a`) | 13,97:1 | OK |
| Lien actif de la barre latérale | `--accent-800` | `--white` | 11,83:1 | OK |

\* Le critère WCAG 1.4.3 ne s'applique pas aux composants inactifs. C'est aussi le cas de `.btn:disabled`, à opacité 0,5, soit environ 2,9:1.

Le voyant `--statusbar-ok` sur `--accent-950` est un élément non textuel. Il atteint 6,48:1, au-dessus du seuil de 3:1.

### Corrections proposées (non appliquées, car elles changent le rendu)

- **`--gray-500` : `#5e7fa8` → `#526e92`**. La teinte est conservée et assombrie d'environ 12 %. On obtient 5,24:1 sur blanc, 4,92:1 sur `--accent-50` et 4,61:1 sur `--gray-100`. Ce changement règle à lui seul les trois échecs principaux, qui touchent 83 usages. Le jeton doit être modifié en même temps dans `mobile/src/styles/app.css`.
- **Texte indicatif des champs** : utiliser `--gray-500`, une fois corrigé, au lieu de `--gray-300` dans `base.css` (`input::placeholder`). Sinon, créer un jeton `--placeholder` d'au moins `#66788e` (4,52:1).

## 4. Couleurs encore codées en dur hors desktop CSS

### TypeScript (`desktop/src/**/*.ts`)

Aucune couleur littérale. Les seuls résultats de recherche sont des faux positifs :

- l'entité HTML `&#039;` dans `components/markdown-lite.ts:10`, `views/conformite/assistant.ts:296`, `views/conformite/rapprochements.ts:25` et `views/conformite/sanctions.ts:36` ;
- le texte « red flags » dans `views/conformite/fiche-analyse.ts:217`.

Le seul style inline coloré, `views/conformite/fiche-analyse.ts:267`, utilise déjà `var(--accent-600)`. `components/reseau.ts` (lignes 264 et 305) injecte des variables d'animation, mais aucune couleur.

### Mobile (`mobile/src/styles/app.css`)

- **Lignes 9 à 33** : le mobile a son propre bloc `:root`, qui duplique les valeurs du desktop (accent, danger, warning, success, gray, white). Les valeurs sont identiques, mais c'est une deuxième source de vérité. La définition de `--gray-950` (l. 26) est en dur au lieu de pointer vers `--accent-950`.
- **Ligne 397** : `background: rgba(6, 26, 58, 0.55);`. Équivaut à `--voile-modal`.
- **Ligne 505** : `color: #000;`, dans `@media print` pour `.imprimable`.

## 5. Brancher le kit officiel CIF (pas encore reçu)

Le kit CIF n'a pas encore été transmis : jetons JSON/CSS, polices, logo. Les valeurs actuelles sont donc provisoires. Les composants ne référencent que les noms de jetons, ce qui permet de brancher le kit sans toucher aux composants. Il suffira de suivre ces étapes à sa réception :

1. **Importer sans modifier.** Placer les jetons du kit dans `desktop/src/styles/cif/`, par exemple `cif-tokens.css` (variables `--cif-*`). Pour un JSON, le convertir en CSS : script Style Dictionary ou conversion manuelle, à faire au moment de la réception. Les importer dans `main.ts` **avant** `tokens.css`.
2. **Faire pointer les jetons VIGIE vers le CIF.** Dans `tokens.css`, remplacer chaque valeur par un alias, par exemple `--accent-700: var(--cif-color-primary-700);` ou `--danger-800: var(--cif-color-error-dark);`. Les noms VIGIE (`--accent-*`, `--gray-*`, `--danger-*`, `--voile-*`…) restent la seule interface que voient les composants.
3. **Tenir une table de correspondance** jeton VIGIE → jeton CIF dans ce document. Un jeton VIGIE sans équivalent dans le CIF (`--reseau-*`, `--statusbar-*`) garde sa valeur locale et doit être validé par le CIF.
4. **Recalculer le tableau de contrastes** de la section 3, avec les mêmes paires et le seuil de 4,5:1. Si une valeur du CIF échoue, le signaler au CIF plutôt que de la corriger localement.
5. **Polices et logo.** Remplacer `--font-text` et `--font-mono` par les familles du kit, avec des fichiers `@font-face` locaux puisque l'application Tauri fonctionne hors ligne. Remplacer le logo utilisé par `.sidebar__logo`.
6. **Mobile.** Remplacer le bloc `:root` de `mobile/src/styles/app.css` par un import du même fichier CIF, ou par un fichier de jetons partagé, pour supprimer la duplication.

Vérification : relancer l'inventaire avec la commande ci-dessous. Elle ne doit renvoyer aucune ligne, à l'exception des noms de propriétés comme `white-space` :

```
grep -nE '#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(' desktop/src/styles/*.css | grep -v tokens.css
```
